//! `take`, `seed` and `reband`: the writers of `kpi/baseline/<lane>.json`. `take` writes measured
//! exact values (`website/ux/core/ratchet.ts:72-105`); `seed` sets a sampled figure from a file of
//! runs: the median as its value, the spread beside it, and the band as its `percent` in
//! `ess/kpi/<lane>.json` (`story:kpi-catalogue-specified` D5); `reband` sets that band again from
//! the committed spread (`story:kpi-sampled-band-holds-runner-spread` D4).

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use spindle_kpi_api::{
    BaselineEntry, EssPresence, Job, KpiBaseline, KpiCatalogue, KpiId, MeasurementKind, Spread,
};

use crate::rules::{Rule, Violation, stale as stale_of};
use crate::{
    Paths, baseline_path, catalogue_path, entry, head, integer, job_name, lane_of,
    no_figure_measured, parse_catalogue, parse_lane, read_baseline, read_catalogue, read_measured,
    tolerance, variants, worse_by, write_atomically,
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
/// created when absent. Refuses, writing nothing, when the directory holds no measurement of a
/// catalogue figure of the lanes (of the job, when given), of either kind, and when a measurement
/// to take is stale. Answers the lines it prints, the last naming the directory, the figures
/// measured and the entries taken.
pub fn take(paths: &Paths, take: &Take) -> Result<Vec<String>> {
    let measured = read_measured(&paths.measured)?;
    let mut lines = Vec::new();
    let mut plans = Vec::new();
    let mut stale = Vec::new();
    let mut commit = None;
    // The figures of the lanes the directory holds a measurement of, of either kind.
    let mut held = 0usize;
    let mut written = 0usize;
    for lane in &take.lanes {
        let variants = variants(paths, lane)?;
        let catalogue = read_catalogue(paths, lane)?
            .ok_or_else(|| anyhow!("lane {lane} has no catalogue {}", catalogue_path(lane)))?;
        // Every lane's baseline is read before any refusal, so one that does not parse keeps its
        // own refusal.
        let existing = read_baseline(paths, lane)?;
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
            held += 1;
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
        plans.push((lane.clone(), variants, existing, taken));
    }
    if held == 0 {
        return Err(no_figure_measured(
            paths,
            &take.lanes,
            take.job.as_ref().map(job_name),
        ));
    }
    if !stale.is_empty() {
        let list: Vec<String> = stale.iter().map(ToString::to_string).collect();
        bail!(
            "take refuses stale measurements, nothing written:\n{}",
            list.join("\n")
        );
    }
    for (lane, variants, existing, taken) in plans {
        if taken.is_empty() {
            continue;
        }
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
                    written += 1;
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
                                written += 1;
                            }
                            None => lines.push(format!("kpi: take: {id} kept at {old}: {value} is worse; AUTHORIZED_BY=<decision id> takes it")),
                        }
                    } else if by < 0 {
                        baseline.figures[at] = fresh(EssPresence::Absent);
                        lines.push(format!("kpi: take: {id} {value}, better than {old}"));
                        changed = true;
                        written += 1;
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
    lines.push(format!(
        "kpi: take: {}: {held} figures of lanes {} measured, {written} taken into the baseline",
        paths.measured_shown(),
        take.lanes.join(",")
    ));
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

/// The factor of the band rule, in percent of the seed's largest deviation from its median: the
/// band is one and a half times it, so the next run of the same runners lies inside it
/// (story:kpi-sampled-band-holds-runner-spread D3: with factor 100 the next of 20 runs lies outside
/// with a chance of 1/21 to 2/21; in the Gate's step history 4 of 79 did, and 0 of 79 with 150).
pub const BAND_FACTOR: i64 = 150;
/// The fewest runs a band is set from (the same story, Why § 3: with 10 runs, 3.4 % of the
/// history's next runs lie outside the band even with factor 150).
pub const MIN_RUNS: usize = 20;

/// The median, the lowest and the highest of `values`; an even count's median is the mean of the
/// two middle values, rounded half up.
pub fn spread_of(values: &[i64]) -> Result<(i64, i64, i64)> {
    let mut values = values.to_vec();
    values.sort_unstable();
    let n = values.len();
    if n == 0 {
        bail!("no value gives no spread");
    }
    let median = if n % 2 == 1 {
        values[n / 2]
    } else {
        // In i128, then back in i64's range.
        let mean = (i128::from(values[n / 2 - 1]) + i128::from(values[n / 2]) + 1).div_euclid(2);
        i64::try_from(mean).context("the median is over i64")?
    };
    Ok((median, values[0], values[n - 1]))
}

/// The band rule: `ceil(factor * max(max - median, median - min) / median)` in whole percent, in
/// i128. `seed` and `reband` call it with [`BAND_FACTOR`].
pub fn band_percent(median: i64, min: i64, max: i64, factor: i64) -> Result<i64> {
    if median <= 0 {
        bail!("a median of {median} gives no band in percent");
    }
    let wide = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let reach = wide(max, median).max(wide(median, min));
    i64::try_from((i128::from(factor) * reach + i128::from(median) - 1) / i128::from(median))
        .context("the band is over i64")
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
    if runs.len() < MIN_RUNS {
        bail!(
            "{} holds {} runs; a band is set from at least {MIN_RUNS} runs, nothing written",
            seed.runs.display(),
            runs.len()
        );
    }
    Ok(runs)
}

/// Sets a sampled figure from at least [`MIN_RUNS`] runs: the median as its value and the spread
/// in `kpi/baseline/<lane>.json`, the band `ceil(150 * max(max - median, median - min) / median)`
/// ([`band_percent`] with [`BAND_FACTOR`]) as its `percent` in `ess/kpi/<lane>.json`. A worse
/// median than the baseline's, or a wider band than the catalogue's, only with `authorized_by`.
/// Answers the lines it prints.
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
    let (old_percent, _) = tolerance(&kpi.tolerance, id)?;
    let had_percent = !kpi.tolerance.percent.is_absent();

    let runs = runs(seed)?;
    let values: Vec<i64> = runs.iter().map(|(_, v)| *v).collect();
    let n = values.len();
    let (median, min, max) = spread_of(&values)?;
    let percent = band_percent(median, min, max, BAND_FACTOR).with_context(|| id.to_owned())?;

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
    let carried = old.map(|o| &o.authorized_by);
    let authorized_by = match (&needs[..], &seed.authorized_by) {
        ([], _) => keep_decision,
        (why, Some(decision)) => {
            not_carried(id, decision, carried, &why.join(" and "))?;
            EssPresence::Present(decision.clone())
        }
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

    let catalogue_next = with_percent(&catalogue_text, &catalogue, &lane, id, percent)?;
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

/// What `reband` sets.
#[derive(Debug, Clone)]
pub struct Reband {
    pub figure: String,
    /// The decision a wider band is set under.
    pub authorized_by: Option<String>,
}

/// Sets a sampled figure's band to the rule of `seed` from its committed spread, without new runs
/// (story:kpi-sampled-band-holds-runner-spread D4): the `percent` in `ess/kpi/<lane>.json`, every
/// other byte kept. A wider band than the catalogue's only with `authorized_by`, which it writes
/// into the baseline entry's `authorized_by`, the entry's value and spread kept; a narrower one
/// needs none and leaves the baseline as it is. Refuses, writing nothing, an exact figure, an
/// entry without a spread and a spread of fewer than [`MIN_RUNS`] runs. Answers the lines it
/// prints.
pub fn reband(paths: &Paths, reband: &Reband) -> Result<Vec<String>> {
    let id = reband.figure.as_str();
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
        bail!("{id} is an exact figure; it has no band to set from a spread");
    }
    let (old_percent, _) = tolerance(&kpi.tolerance, id)?;
    let mut baseline = read_baseline(paths, &lane)?
        .ok_or_else(|| anyhow!("{id}: {} does not exist", baseline_path(&lane)))?;
    let at = baseline
        .figures
        .iter()
        .position(|e| e.id.0 == id)
        .ok_or_else(|| anyhow!("{id} has no entry in {}", baseline_path(&lane)))?;
    let EssPresence::Present(spread) = &baseline.figures[at].spread else {
        bail!(
            "{id} has no spread in {}; task kpi:seed sets it from at least {MIN_RUNS} runs",
            baseline_path(&lane)
        );
    };
    let runs = integer(&spread.runs, id)?;
    if runs < i64::try_from(MIN_RUNS).context("MIN_RUNS")? {
        bail!(
            "{id}: its spread holds {runs} runs; a band is set from at least {MIN_RUNS} runs, task kpi:seed sets it"
        );
    }
    let (median, min, max) = (
        integer(&spread.median, id)?,
        integer(&spread.min, id)?,
        integer(&spread.max, id)?,
    );
    let percent = band_percent(median, min, max, BAND_FACTOR).with_context(|| id.to_owned())?;
    if percent == old_percent {
        return Ok(vec![format!(
            "kpi: reband: {id} band {percent} % from its spread of {runs} runs is the catalogue's; nothing written"
        )]);
    }
    let widened = percent > old_percent;
    if widened {
        let Some(decision) = &reband.authorized_by else {
            bail!(
                "{id}: the band {percent} % is wider than the catalogue's {old_percent} %; AUTHORIZED_BY=<decision id> sets it, nothing written"
            );
        };
        not_carried(
            id,
            decision,
            Some(&baseline.figures[at].authorized_by),
            &format!("the band {percent} % is wider than the catalogue's {old_percent} %"),
        )?;
        baseline.figures[at].authorized_by = EssPresence::Present(decision.clone());
    }

    let catalogue_next = with_percent(&catalogue_text, &catalogue, &lane, id, percent)?;
    let mut wrote = vec![catalogue_path(&lane)];
    let decided = match (&reband.authorized_by, widened) {
        (Some(decision), true) => {
            write_baseline(paths, &lane, &baseline)?;
            wrote.insert(0, baseline_path(&lane));
            format!(", authorized by {decision}")
        }
        _ => String::new(),
    };
    write_atomically(&catalogue_file, &catalogue_next)?;
    Ok(vec![format!(
        "kpi: reband: {id} band {old_percent} % to {percent} % from its spread of {runs} runs (median {median}, min {min}, max {max}){decided}; wrote {}",
        wrote.join(" and ")
    )])
}

/// Refuses a decision the baseline entry carries already: `check` reads a decision the compared
/// entry carries as none (`rules::widened`), so writing it again would leave a baseline the next
/// check refuses (story:kpi-sampled-band-holds-runner-spread, adversary round 1 F1).
fn not_carried(
    id: &str,
    decision: &str,
    carried: Option<&EssPresence<String>>,
    why: &str,
) -> Result<()> {
    if let Some(EssPresence::Present(old)) = carried
        && old == decision
    {
        bail!(
            "{id}: {why}, and the entry already carries {decision}; check reads a decision the compared entry carries as none, so name a decision of this change, nothing written"
        );
    }
    Ok(())
}

/// The catalogue text with the tolerance of the entry `id` set to `percent`, its `absolute` kept
/// and every other byte kept; refused when the text does not parse back to exactly that.
fn with_percent(
    text: &str,
    catalogue: &KpiCatalogue,
    lane: &str,
    id: &str,
    percent: i64,
) -> Result<String> {
    let kpi = catalogue
        .figures
        .iter()
        .find(|k| k.id.0 == id)
        .ok_or_else(|| anyhow!("{id} has no entry in {}", catalogue_path(lane)))?;
    let (_, absolute) = tolerance(&kpi.tolerance, id)?;
    let band = if kpi.tolerance.absolute.is_absent() {
        format!("{{ \"percent\": {percent} }}")
    } else {
        format!("{{ \"percent\": {percent}, \"absolute\": {absolute} }}")
    };
    let next = set_tolerance(text, id, &band)?;
    let parsed = parse_catalogue(&next, &catalogue_path(lane))?;
    let written = parsed
        .figures
        .iter()
        .find(|k| k.id.0 == id)
        .map(|k| tolerance(&k.tolerance, id))
        .transpose()?;
    if written != Some((percent, absolute)) || parsed.figures.len() != catalogue.figures.len() {
        bail!(
            "{}: the tolerance of {id} could not be set in place",
            catalogue_path(lane)
        );
    }
    Ok(next)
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
