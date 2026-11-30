//! `take` and `seed`: the two writers of `kpi/baseline/<lane>.json`. `take` writes measured exact
//! values (`website/ux/core/ratchet.ts:72-105`); `seed` sets a sampled figure from a file of runs:
//! the median as its value, the spread beside it, and the band as its `percent` in
//! `ess/kpi/<lane>.json` (`story:kpi-catalogue-specified` D5).

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use spindle_kpi_api::{
    BaselineEntry, EssPresence, Job, KpiBaseline, KpiId, MeasurementKind, Spread,
};

use crate::rules::{Rule, Violation, stale as stale_of};
use crate::{
    Paths, baseline_path, catalogue_path, entry, head, integer, job_name, lane_of, parse_catalogue,
    parse_lane, read_baseline, read_catalogue, read_measured, tolerance, variants, worse_by,
    write_atomically,
};

/// What `take` takes.
#[derive(Debug, Clone)]
pub struct Take {
    pub lanes: Vec<String>,
    /// Only the figures of this job, when given.
    pub job: Option<Job>,
    /// The commit the measurements must be of; `None` is `HEAD`.
    pub commit: Option<String>,
    /// The run the measurements must be of: `GITHUB_RUN_ID` when set.
    pub run: Option<String>,
    /// The decision a worse value is taken under.
    pub authorized_by: Option<String>,
}

/// Writes the measured exact values of the lanes into their baselines: a better value replaces the
/// old one, a worse one only with `authorized_by`, which it records; a lane's baseline file is
/// created when absent. Refuses, writing nothing, when a measurement to take is stale. Answers the
/// lines it prints.
pub fn take(paths: &Paths, take: &Take) -> Result<Vec<String>> {
    let measured = read_measured(&paths.measured)?;
    let mut lines = Vec::new();
    let mut plans = Vec::new();
    let mut stale = Vec::new();
    let mut commit = None;
    for lane in &take.lanes {
        let variants = variants(paths, lane)?;
        let catalogue = read_catalogue(paths, lane)?
            .ok_or_else(|| anyhow!("lane {lane} has no catalogue {}", catalogue_path(lane)))?;
        let mut taken = Vec::new();
        for id in &variants {
            let Some(kpi) = catalogue.figures.iter().find(|k| &k.id.0 == id) else {
                continue;
            };
            if take
                .job
                .as_ref()
                .is_some_and(|job| job_name(job) != job_name(&kpi.job))
            {
                continue;
            }
            let Some(m) = measured.get(id) else { continue };
            if matches!(*kpi.kind, MeasurementKind::Sampled) {
                lines.push(format!("kpi: take: {id} is sampled; task kpi:seed sets it"));
                continue;
            }
            if commit.is_none() {
                commit = Some(match &take.commit {
                    Some(c) => c.clone(),
                    None => head(&paths.root)?,
                });
            }
            if let Some(why) = stale_of(
                m,
                commit.as_deref().unwrap_or_default(),
                take.run.as_deref(),
            ) {
                stale.push(Violation {
                    rule: Rule::Stale,
                    id: id.clone(),
                    detail: why,
                });
                continue;
            }
            taken.push((id.clone(), integer(&m.value, id)?, (*kpi.better).clone()));
        }
        plans.push((lane.clone(), variants, taken));
    }
    if !stale.is_empty() {
        let list: Vec<String> = stale.iter().map(ToString::to_string).collect();
        bail!(
            "take refuses stale measurements, nothing written:\n{}",
            list.join("\n")
        );
    }
    for (lane, variants, taken) in plans {
        if taken.is_empty() {
            continue;
        }
        let existing = read_baseline(paths, &lane)?;
        let created = existing.is_none();
        let mut baseline = existing.unwrap_or(KpiBaseline {
            figures: Vec::new(),
            lane: Box::new(parse_lane(&lane)?),
        });
        let mut changed = created;
        for (id, value, better) in taken {
            let position = baseline.figures.iter().position(|e| e.id.0 == id);
            let fresh = |authorized_by: EssPresence<String>| {
                Box::new(BaselineEntry {
                    authorized_by,
                    id: Box::new(KpiId(id.clone())),
                    spread: EssPresence::Absent,
                    value: value.into(),
                })
            };
            match position {
                None => {
                    baseline.figures.push(fresh(EssPresence::Absent));
                    lines.push(format!("kpi: take: {id} {value}, a new entry"));
                    changed = true;
                }
                Some(at) => {
                    let old = integer(&baseline.figures[at].value, &id)?;
                    let by = worse_by(value, old, &better);
                    if by > 0 {
                        match &take.authorized_by {
                            Some(decision) => {
                                baseline.figures[at] = fresh(EssPresence::Present(decision.clone()));
                                lines.push(format!("kpi: take: {id} {value}, worse than {old}, authorized by {decision}"));
                                changed = true;
                            }
                            None => lines.push(format!("kpi: take: {id} kept at {old}: {value} is worse; AUTHORIZED_BY=<decision id> takes it")),
                        }
                    } else if by < 0 {
                        baseline.figures[at] = fresh(EssPresence::Absent);
                        lines.push(format!("kpi: take: {id} {value}, better than {old}"));
                        changed = true;
                    }
                }
            }
        }
        if changed {
            order(&mut baseline, &variants);
            write_baseline(paths, &lane, &baseline)?;
            lines.push(format!("kpi: take: wrote {}", baseline_path(&lane)));
        }
    }
    Ok(lines)
}

/// Orders the entries as the lane enum orders its variants, ids it does not hold last.
fn order(baseline: &mut KpiBaseline, variants: &[String]) {
    baseline.figures.sort_by_key(|e| {
        variants
            .iter()
            .position(|v| *v == e.id.0)
            .unwrap_or(usize::MAX)
    });
}

fn write_baseline(paths: &Paths, lane: &str, baseline: &KpiBaseline) -> Result<()> {
    let text = serde_json::to_string_pretty(baseline).context("serialising the baseline")?;
    write_atomically(&paths.baseline(lane), &format!("{text}\n"))
}

/// What `seed` sets.
#[derive(Debug, Clone)]
pub struct Seed {
    pub figure: String,
    /// A file of `<run-id> <value>` lines.
    pub runs: PathBuf,
    /// The decision a worse median or a wider band is set under.
    pub authorized_by: Option<String>,
}

/// The runs of a seed file, in file order.
fn runs(seed: &Seed) -> Result<Vec<(String, i64)>> {
    let text = fs::read_to_string(&seed.runs)
        .with_context(|| format!("reading {}", seed.runs.display()))?;
    let mut runs = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => {}
            [run, value] => {
                let value = value.parse().map_err(|_| {
                    anyhow!("{}:{}: {value} is no integer", seed.runs.display(), n + 1)
                })?;
                runs.push(((*run).to_owned(), value));
            }
            _ => bail!(
                "{}:{}: not a line `<run-id> <value>`",
                seed.runs.display(),
                n + 1
            ),
        }
    }
    if runs.is_empty() {
        bail!("{} holds no run", seed.runs.display());
    }
    Ok(runs)
}

/// Sets a sampled figure from its runs: the median as its value and the spread in
/// `kpi/baseline/<lane>.json`, the band `ceil(100 * max(max - median, median - min) / median)` as
/// its `percent` in `ess/kpi/<lane>.json`. A worse median than the baseline's, or a wider band
/// than the catalogue's, only with `authorized_by`. Answers the lines it prints.
pub fn seed(paths: &Paths, seed: &Seed) -> Result<Vec<String>> {
    let id = seed.figure.as_str();
    let lane = lane_of(paths, id)?
        .ok_or_else(|| anyhow!("{id} is a variant of no lane enum spindle.kpi_<lane>.Figure"))?;
    let catalogue_file = paths.catalogue(&lane);
    let catalogue_text = fs::read_to_string(&catalogue_file)
        .with_context(|| format!("reading {}", catalogue_file.display()))?;
    let catalogue = parse_catalogue(&catalogue_text, &catalogue_path(&lane))?;
    let kpi = catalogue
        .figures
        .iter()
        .find(|k| k.id.0 == id)
        .ok_or_else(|| anyhow!("{id} has no entry in {}", catalogue_path(&lane)))?;
    if matches!(*kpi.kind, MeasurementKind::Exact) {
        bail!("{id} is an exact figure; task kpi:take writes it");
    }
    let (old_percent, absolute) = tolerance(&kpi.tolerance, id)?;
    let had_percent = !kpi.tolerance.percent.is_absent();

    let runs = runs(seed)?;
    let mut values: Vec<i64> = runs.iter().map(|(_, v)| *v).collect();
    values.sort_unstable();
    let n = values.len();
    let median = if n % 2 == 1 {
        values[n / 2]
    } else {
        // The mean of the two middle values, rounded half up; in i128, then back in i64's range.
        let mean = (i128::from(values[n / 2 - 1]) + i128::from(values[n / 2]) + 1).div_euclid(2);
        i64::try_from(mean).context("the median is over i64")?
    };
    let (min, max) = (values[0], values[n - 1]);
    if median <= 0 {
        bail!("{id}: a median of {median} gives no band in percent");
    }
    let wide = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let reach = wide(max, median).max(wide(median, min));
    let percent = i64::try_from((100 * reach + i128::from(median) - 1) / i128::from(median))
        .context("the band is over i64")?;

    let existing = read_baseline(paths, &lane)?;
    let old = existing.as_ref().and_then(|b| entry(b, id));
    let mut needs = Vec::new();
    let mut keep_decision = EssPresence::Absent;
    // The band is held against the catalogue's own, whether or not the baseline has an entry yet.
    if had_percent && percent > old_percent {
        needs.push(format!(
            "the band {percent} % is wider than the catalogue's {old_percent} %"
        ));
    }
    if let Some(old) = old {
        let old_value = integer(&old.value, id)?;
        if worse_by(median, old_value, &kpi.better) > 0 {
            needs.push(format!(
                "the median {median} is worse than the baseline {old_value}"
            ));
        }
        if old_value == median {
            keep_decision = old.authorized_by.clone();
        }
    }
    let authorized_by = match (&needs[..], &seed.authorized_by) {
        ([], _) => keep_decision,
        (_, Some(decision)) => EssPresence::Present(decision.clone()),
        (why, None) => bail!(
            "{id}: {}; AUTHORIZED_BY=<decision id> sets it, nothing written",
            why.join(" and ")
        ),
    };

    let first = runs.first().map(|(r, _)| r.clone()).unwrap_or_default();
    let last = runs.last().map(|(r, _)| r.clone()).unwrap_or_default();
    let fresh = Box::new(BaselineEntry {
        authorized_by,
        id: Box::new(KpiId(id.to_owned())),
        spread: EssPresence::Present(Box::new(Spread {
            first_run: first,
            last_run: last,
            max: max.into(),
            median: median.into(),
            min: min.into(),
            runs: i64::try_from(n).context("too many runs")?.into(),
        })),
        value: median.into(),
    });
    let mut baseline = existing.unwrap_or(KpiBaseline {
        figures: Vec::new(),
        lane: Box::new(parse_lane(&lane)?),
    });
    match baseline.figures.iter().position(|e| e.id.0 == id) {
        Some(at) => baseline.figures[at] = fresh,
        None => baseline.figures.push(fresh),
    }
    order(&mut baseline, &variants(paths, &lane)?);

    let band = if kpi.tolerance.absolute.is_absent() {
        format!("{{ \"percent\": {percent} }}")
    } else {
        format!("{{ \"percent\": {percent}, \"absolute\": {absolute} }}")
    };
    let catalogue_next = set_tolerance(&catalogue_text, id, &band)?;
    let parsed = parse_catalogue(&catalogue_next, &catalogue_path(&lane))?;
    let written = parsed
        .figures
        .iter()
        .find(|k| k.id.0 == id)
        .map(|k| tolerance(&k.tolerance, id))
        .transpose()?;
    if written != Some((percent, absolute)) || parsed.figures.len() != catalogue.figures.len() {
        bail!(
            "{}: the tolerance of {id} could not be set in place",
            catalogue_path(&lane)
        );
    }
    write_baseline(paths, &lane, &baseline)?;
    write_atomically(&catalogue_file, &catalogue_next)?;
    Ok(vec![format!(
        "kpi: seed: {id} {median} from {n} runs ({} to {}), min {min}, max {max}, band {percent} %; wrote {} and {}",
        runs[0].0,
        runs[n - 1].0,
        baseline_path(&lane),
        catalogue_path(&lane)
    )])
}

/// The catalogue text with the tolerance object of the entry `id` replaced by `band`, every other
/// byte kept.
fn set_tolerance(text: &str, id: &str, band: &str) -> Result<String> {
    let quoted = format!("\"{id}\"");
    let mut from = 0;
    let start = loop {
        let at = from
            + text[from..]
                .find(&quoted)
                .ok_or_else(|| anyhow!("no entry \"id\": {quoted}"))?;
        let before = text[..at].trim_end();
        if let Some(key) = before.strip_suffix(':')
            && key.trim_end().ends_with("\"id\"")
        {
            break at + quoted.len();
        }
        from = at + quoted.len();
    };
    let end = text[start..]
        .find("\"id\"")
        .map_or(text.len(), |n| start + n);
    let key = start
        + text[start..end]
            .find("\"tolerance\"")
            .ok_or_else(|| anyhow!("the entry {id} has no tolerance after its id"))?;
    let open = key
        + text[key..end]
            .find('{')
            .ok_or_else(|| anyhow!("the tolerance of {id} is no object"))?;
    let close = open
        + text[open..end]
            .find('}')
            .ok_or_else(|| anyhow!("the tolerance of {id} does not close"))?;
    Ok(format!("{}{band}{}", &text[..open], &text[close + 1..]))
}
