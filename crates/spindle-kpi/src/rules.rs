//! `check`: the measurements of one job and its lanes held against each lane's enum, catalogue and
//! baseline, and the baseline held against the one on a compared revision. Ports the four rules of
//! `website/ux/core/ratchet.ts:40-70` and adds `stale` and `unmatched`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use anyhow::{Result, bail};
use spindle_kpi_api::{
    EssPresence, Job, Kpi, KpiBaseline, KpiCatalogue, Measurement, MeasurementKind,
};

use crate::{
    Paths, band, baseline_path, catalogue_path, ci_run, entry, git, head, integer, job_name,
    lane_name, lanes, no_figure_measured, parse_baseline, parse_catalogue, read_baseline,
    read_catalogue, read_measured, tolerance, variants, worse_by,
};

/// The six rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// A measured value worse than the baseline by more than the figure's band.
    Worse,
    /// A measured value better than the baseline by more than the figure's band, exact or sampled:
    /// a figure with band 0 on any improvement, one with a band only past it, so a few units of
    /// noise inside the band are not a change to take.
    ImprovedNotTaken,
    Missing,
    BaselineWorseWithoutDecision,
    Stale,
    Unmatched,
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Rule::Worse => "worse",
            Rule::ImprovedNotTaken => "improved-not-taken",
            Rule::Missing => "missing",
            Rule::BaselineWorseWithoutDecision => "baseline-worse-without-decision",
            Rule::Stale => "stale",
            Rule::Unmatched => "unmatched",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub rule: Rule,
    pub id: String,
    pub detail: String,
}

impl fmt::Display for Violation {
    /// `kpi: <rule> <id>: <detail>`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "kpi: {} {}: {}", self.rule, self.id, self.detail)
    }
}

/// What `check` holds.
#[derive(Debug, Clone)]
pub struct Check {
    pub job: Job,
    pub lanes: Vec<String>,
    /// The compared revision; `None` skips `baseline-worse-without-decision`.
    pub against: Option<String>,
    /// The commit the measurements must be of; `None` is `HEAD`.
    pub commit: Option<String>,
    /// The run the measurements must be of: `GITHUB_RUN_ID` when set.
    pub run: Option<String>,
    /// Whether sampled figures are compared: on CI, `GITHUB_ACTIONS=true`, where their bands were measured.
    pub on_ci: bool,
    /// Figures the caller did not measure on purpose (the Gate's test build on a Rust cache miss,
    /// `scripts/kpi-cache-hit.sh`): neither missing nor compared, each named in a note.
    pub not_held: Vec<String>,
}

impl Check {
    /// The check of `job` and `lanes` with the run and CI read from the environment.
    pub fn from_env(
        job: Job,
        lanes: Vec<String>,
        against: Option<String>,
        commit: Option<String>,
        not_held: Vec<String>,
    ) -> Check {
        Check {
            job,
            lanes,
            against,
            commit,
            run: ci_run(),
            on_ci: std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true"),
            not_held,
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    /// Lines that are not violations: a lane not held, a figure not compared.
    pub notes: Vec<String>,
    pub violations: Vec<Violation>,
    pub held: usize,
    pub compared: usize,
}

/// The expected commit, read once and only when a measurement is compared.
struct Expected<'a> {
    paths: &'a Paths,
    given: Option<String>,
    head: Option<String>,
}

impl Expected<'_> {
    fn commit(&mut self) -> Result<String> {
        if let Some(given) = &self.given {
            return Ok(given.clone());
        }
        if self.head.is_none() {
            self.head = Some(head(&self.paths.root)?);
        }
        Ok(self.head.clone().unwrap_or_default())
    }
}

/// Why a measurement is stale, or `None` when it is of the expected commit and run.
pub fn stale(m: &Measurement, commit: &str, run: Option<&str>) -> Option<String> {
    if m.commit != commit {
        return Some(format!(
            "measured at commit {}, expected {commit}",
            m.commit
        ));
    }
    match (run, &m.run) {
        (Some(run), EssPresence::Present(of)) if of != run => {
            Some(format!("measured in run {of}, expected run {run}"))
        }
        (Some(run), EssPresence::Absent) => {
            Some(format!("measured in no CI run, expected run {run}"))
        }
        _ => None,
    }
}

/// Runs the check. An error is a refusal (a document that does not parse, a lane with no enum, a
/// revision that does not resolve, a `not_held` id no lane enum holds, and, decided after every
/// document is read, a measurement directory that holds no measurement of a figure of the job in
/// the lanes it holds, of either kind, while those lanes hold one); violations are in the report.
pub fn check(paths: &Paths, check: &Check) -> Result<Report> {
    let mut report = Report::default();
    let measured = read_measured(&paths.measured)?;
    let all = lanes(paths)?;
    let known: BTreeSet<&str> = all.values().flatten().map(String::as_str).collect();
    for id in measured.keys() {
        if !known.contains(id.as_str()) {
            report.violations.push(Violation {
                rule: Rule::Missing,
                id: id.clone(),
                detail: "a measurement whose id no lane enum spindle.kpi_<lane>.Figure holds"
                    .into(),
            });
        }
    }
    for id in &check.not_held {
        if !known.contains(id.as_str()) {
            bail!("--not-held {id}: no lane enum spindle.kpi_<lane>.Figure holds it");
        }
    }
    if let Some(rev) = &check.against
        && git(
            &paths.root,
            &["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")],
        )?
        .is_none()
    {
        bail!("the compared revision {rev} does not resolve");
    }
    if check.against.is_none() {
        report
            .notes
            .push("kpi: --against none: no baseline is compared with another revision".into());
    }
    let mut expected = Expected {
        paths,
        given: check.commit.clone(),
        head: None,
    };
    let job = job_name(&check.job);
    // The figures of the job in the lanes held, of either kind: the directory must hold one.
    let mut about = BTreeSet::new();
    for lane in &check.lanes {
        let variants = variants(paths, lane)?;
        let catalogue = read_catalogue(paths, lane)?.unwrap_or(KpiCatalogue {
            figures: Vec::new(),
            lane: Box::new(spindle_kpi_api::Lane::Test),
        });
        let old = match &check.against {
            Some(rev) => on_revision(paths, lane, rev)?,
            None => None,
        };
        let Some(baseline) = read_baseline(paths, lane)? else {
            match (&old, &check.against) {
                // A baseline file the compared revision holds and this tree does not: every rule of
                // the lane would be off, so each of its figures of the job is a baseline made worse,
                // which no entry can authorize.
                (Some((old_baseline, old_catalogue)), Some(rev)) => {
                    for e in &old_baseline.figures {
                        let id = e.id.0.as_str();
                        let of_job = |c: &KpiCatalogue| {
                            c.figures
                                .iter()
                                .find(|k| k.id.0 == id)
                                .map(|k| job_name(&k.job) == job)
                        };
                        let held = of_job(&catalogue)
                            .or_else(|| old_catalogue.as_ref().and_then(of_job))
                            .unwrap_or(true);
                        if held {
                            report.violations.push(Violation {
                                rule: Rule::BaselineWorseWithoutDecision,
                                id: id.to_owned(),
                                detail: format!(
                                    "{} holds it on {rev} and is gone from this tree, which drops every rule of lane {lane}",
                                    baseline_path(lane)
                                ),
                            });
                        }
                    }
                }
                _ => report.notes.push(format!(
                    "kpi: lane {lane}: not held: no {} yet",
                    baseline_path(lane)
                )),
            }
            continue;
        };
        report.held += 1;
        unmatched(lane, &variants, &catalogue, &baseline, &mut report);
        if let (None, Some(rev)) = (&old, &check.against) {
            report.notes.push(format!(
                "kpi: lane {lane}: no {} on {rev}; the baseline is not compared with it",
                baseline_path(lane)
            ));
        }
        for id in &variants {
            let Some(kpi) = catalogue.figures.iter().find(|k| &k.id.0 == id) else {
                continue;
            };
            let Some(base) = entry(&baseline, id) else {
                continue;
            };
            if lane_name(&kpi.lane) != lane || job_name(&kpi.job) != job {
                continue;
            }
            let not_held = check.not_held.contains(id);
            if !not_held {
                about.insert(id.clone());
            }
            let base_value = integer(&base.value, &format!("{}: {id}", baseline_path(lane)))?;
            let tol = tolerance(&kpi.tolerance, id)?;
            if let Some((old_baseline, old_catalogue)) = &old {
                widened(
                    id,
                    kpi,
                    base_value,
                    tol,
                    &base.authorized_by,
                    old_baseline,
                    old_catalogue.as_ref(),
                    &mut report,
                )?;
            }
            if not_held {
                report
                    .notes
                    .push(format!("kpi: lane {lane}: {id}: not held (--not-held)"));
                continue;
            }
            let sampled = matches!(*kpi.kind, MeasurementKind::Sampled);
            if sampled && !check.on_ci {
                report.notes.push(format!("kpi: lane {lane}: {id} is sampled and is compared only on CI (GITHUB_ACTIONS=true)"));
                continue;
            }
            let Some(m) = measured.get(id) else {
                report.violations.push(Violation {
                    rule: Rule::Missing,
                    id: id.clone(),
                    detail: format!("a figure of job {job} with no measurement"),
                });
                continue;
            };
            if let Some(why) = stale(m, &expected.commit()?, check.run.as_deref()) {
                report.violations.push(Violation {
                    rule: Rule::Stale,
                    id: id.clone(),
                    detail: why,
                });
                continue;
            }
            report.compared += 1;
            let value = integer(&m.value, id)?;
            let by = worse_by(value, base_value, &kpi.better);
            let band = band(base_value, tol);
            let better = crate::direction_name(&kpi.better);
            if by > band {
                report.violations.push(Violation {
                    rule: Rule::Worse,
                    id: id.clone(),
                    detail: format!(
                        "{value} against the baseline {base_value}, {better} is better, band {band}"
                    ),
                });
            } else if -by > band {
                let edge = if band > 0 {
                    format!(", band {band}")
                } else {
                    String::new()
                };
                report.violations.push(Violation {
                    rule: Rule::ImprovedNotTaken,
                    id: id.clone(),
                    detail: format!("{value} against the baseline {base_value}{edge}: take it into the baseline in this change (task kpi:take, or kpi:seed for a sampled figure)"),
                });
            }
        }
    }
    if !about.is_empty() && !about.iter().any(|id| measured.contains_key(id)) {
        return Err(no_figure_measured(paths, &check.lanes, Some(job)));
    }
    Ok(report)
}

/// `unmatched`: the lane enum, the catalogue and the baseline hold one entry per id each.
fn unmatched(
    lane: &str,
    variants: &[String],
    catalogue: &KpiCatalogue,
    baseline: &KpiBaseline,
    report: &mut Report,
) {
    let mut push = |id: &str, detail: String| {
        report.violations.push(Violation {
            rule: Rule::Unmatched,
            id: id.to_owned(),
            detail,
        })
    };
    let catalogue_file = catalogue_path(lane);
    let baseline_file = baseline_path(lane);
    let enum_name = format!("spindle.kpi_{lane}.Figure");
    if lane_name(&baseline.lane) != lane {
        push(
            lane,
            format!("{baseline_file} names lane {}", lane_name(&baseline.lane)),
        );
    }
    for id in variants {
        if !catalogue.figures.iter().any(|k| &k.id.0 == id) {
            push(
                id,
                format!("variant of {enum_name} without an entry in {catalogue_file}"),
            );
        }
        if entry(baseline, id).is_none() {
            push(
                id,
                format!("variant of {enum_name} without an entry in {baseline_file}"),
            );
        }
    }
    let mut seen = BTreeMap::<&str, usize>::new();
    for kpi in &catalogue.figures {
        let id = kpi.id.0.as_str();
        *seen.entry(id).or_default() += 1;
        if !variants.iter().any(|v| v == id) {
            push(
                id,
                format!("an entry of {catalogue_file} that {enum_name} does not hold"),
            );
        } else if lane_name(&kpi.lane) != lane {
            push(
                id,
                format!(
                    "an entry of {catalogue_file} of lane {}",
                    lane_name(&kpi.lane)
                ),
            );
        }
    }
    for (id, n) in seen.iter().filter(|(_, n)| **n > 1) {
        push(id, format!("{n} entries in {catalogue_file}"));
    }
    let mut seen = BTreeMap::<&str, usize>::new();
    for e in &baseline.figures {
        let id = e.id.0.as_str();
        *seen.entry(id).or_default() += 1;
        if !variants.iter().any(|v| v == id) {
            push(
                id,
                format!("an entry of {baseline_file} that {enum_name} does not hold"),
            );
        }
    }
    for (id, n) in seen.iter().filter(|(_, n)| **n > 1) {
        push(id, format!("{n} entries in {baseline_file}"));
    }
}

/// The lane's baseline and catalogue on the compared revision, or `None` when the revision has no
/// baseline file of the lane.
fn on_revision(
    paths: &Paths,
    lane: &str,
    rev: &str,
) -> Result<Option<(KpiBaseline, Option<KpiCatalogue>)>> {
    let show = |rel: &str| -> Result<Option<String>> {
        let spec = format!("{rev}:./{rel}");
        if git(&paths.root, &["cat-file", "-e", &spec])?.is_none() {
            return Ok(None);
        }
        match git(&paths.root, &["show", &spec])? {
            Some(text) => Ok(Some(text)),
            None => bail!("git show {spec} failed"),
        }
    };
    let Some(baseline) = show(&baseline_path(lane))? else {
        return Ok(None);
    };
    let baseline = parse_baseline(&baseline, &format!("{rev}:{}", baseline_path(lane)))?;
    let catalogue = match show(&catalogue_path(lane))? {
        Some(text) => Some(parse_catalogue(
            &text,
            &format!("{rev}:{}", catalogue_path(lane)),
        )?),
        None => None,
    };
    Ok(Some((baseline, catalogue)))
}

/// `baseline-worse-without-decision`: against the compared revision, a baseline value worse, a
/// tolerance wider, `better` flipped, or an exact figure made sampled, without a decision of this
/// change: an `authorized_by` on the baseline entry that the compared entry does not carry already
/// (a decision carried over authorized the compared value, not a further one).
#[allow(clippy::too_many_arguments)]
fn widened(
    id: &str,
    kpi: &Kpi,
    value: i64,
    (percent, absolute): (i64, i64),
    authorized_by: &EssPresence<String>,
    old_baseline: &KpiBaseline,
    old_catalogue: Option<&KpiCatalogue>,
    report: &mut Report,
) -> Result<()> {
    let Some(old) = entry(old_baseline, id) else {
        return Ok(());
    };
    if let EssPresence::Present(decision) = authorized_by
        && old.authorized_by != EssPresence::Present(decision.clone())
    {
        return Ok(());
    }
    let without = match authorized_by {
        EssPresence::Present(decision) => format!(
            "and its authorized_by {decision} is the compared entry's, no decision of this change"
        ),
        EssPresence::Absent => "and the entry has no authorized_by".to_owned(),
    };
    let mut push = |detail: String| {
        report.violations.push(Violation {
            rule: Rule::BaselineWorseWithoutDecision,
            id: id.to_owned(),
            detail: format!("{detail} on the compared revision, {without}"),
        })
    };
    let old_kpi = old_catalogue.and_then(|c| c.figures.iter().find(|k| k.id.0 == id));
    let old_value = integer(&old.value, id)?;
    if worse_by(value, old_value, &kpi.better) > 0 {
        push(format!("baseline {value} is worse than {old_value}"));
    }
    if let Some(old_kpi) = old_kpi {
        let (old_percent, old_absolute) = tolerance(&old_kpi.tolerance, id)?;
        if percent > old_percent || absolute > old_absolute {
            push(format!(
                "tolerance percent {percent}, absolute {absolute} is wider than percent {old_percent}, absolute {old_absolute}"
            ));
        }
        if old_kpi.better != kpi.better {
            push(format!(
                "{} is better, {} is better",
                crate::direction_name(&kpi.better),
                crate::direction_name(&old_kpi.better)
            ));
        }
        if matches!(*old_kpi.kind, MeasurementKind::Exact)
            && matches!(*kpi.kind, MeasurementKind::Sampled)
        {
            push("sampled, compared within a band and only on CI; exact".to_owned());
        }
    }
    Ok(())
}
