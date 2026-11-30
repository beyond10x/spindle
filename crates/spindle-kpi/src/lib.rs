//! `spindle-kpi`: the one writer of Spindle's key-figure measurements and the one judge of them.
//!
//! A measurement is one file `target/kpi/measured/<id>.json` (`spindle.kpi.Measurement`), written
//! by [`record`]. [`rules::check`] holds the measurements of one job and its lanes against each
//! lane's generated enum `spindle.kpi_<lane>.Figure`, its catalogue `ess/kpi/<lane>.json` and its
//! baseline `kpi/baseline/<lane>.json`; [`baseline::take`], [`baseline::seed`] and
//! [`baseline::reband`] write the baseline.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;
use spindle_kpi_api::{
    BaselineEntry, Direction, Job, KpiBaseline, KpiCatalogue, Lane, Measurement, Spread, Tolerance,
};

pub mod baseline;
pub mod measure;
pub mod record;
pub mod rules;

pub use record::record;

/// Where the generated schemas of the lane enums are, relative to the workspace root.
pub const SCHEMAS: &str = "ess/generated/jsonschema/schema/types";
/// Where measurements are written, relative to the workspace root.
pub const MEASURED: &str = "target/kpi/measured";

/// The files of one workspace: its root and the directory of measurements read or written.
#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub measured: PathBuf,
}

impl Paths {
    /// The workspace at `root`, measurements in `target/kpi/measured`.
    pub fn new(root: impl Into<PathBuf>) -> Paths {
        let root = root.into();
        let measured = root.join(MEASURED);
        Paths { root, measured }
    }

    /// The same workspace reading measurements from `dir` (relative to the root unless absolute).
    pub fn with_measured(mut self, dir: impl AsRef<Path>) -> Paths {
        self.measured = self.root.join(dir);
        self
    }

    pub fn schema(&self, lane: &str) -> PathBuf {
        self.root
            .join(SCHEMAS)
            .join(format!("spindle.kpi_{lane}.Figure.schema.json"))
    }

    pub fn catalogue(&self, lane: &str) -> PathBuf {
        self.root.join(catalogue_path(lane))
    }

    pub fn baseline(&self, lane: &str) -> PathBuf {
        self.root.join(baseline_path(lane))
    }

    /// The directory of measurements as given, relative to the root unless it was absolute.
    pub fn measured_shown(&self) -> String {
        self.measured
            .strip_prefix(&self.root)
            .unwrap_or(&self.measured)
            .display()
            .to_string()
    }
}

/// Where a measurement directory downloaded from a CI run sits for a run on a build node.
pub const DOWNLOADED_HINT: &str = "a directory downloaded for a run on a build node sits in the tree, outside target/ and outside every path .gitignore names (for example kpi-measured/ at the root, removed after the take): the build node receives the tree without either";

/// The refusal of a measurement directory that holds no measurement of the call's figures: one
/// that does not exist, is empty or holds only figures of other lanes or jobs. `job` is the job
/// the call is about, when it names one.
pub fn no_figure_measured(paths: &Paths, lanes: &[String], job: Option<&str>) -> anyhow::Error {
    let dir = paths.measured_shown();
    let state = if paths.measured.exists() {
        "holds"
    } else {
        "does not exist, so it holds"
    };
    let of = match job {
        Some(job) => format!("job {job} in lanes {}", lanes.join(",")),
        None => format!("lanes {}", lanes.join(",")),
    };
    anyhow!(
        "the measurement directory {dir} {state} no measurement of a figure of {of}; {DOWNLOADED_HINT}"
    )
}

/// `ess/kpi/<lane>.json`, relative to the root.
pub fn catalogue_path(lane: &str) -> String {
    format!("ess/kpi/{lane}.json")
}

/// `kpi/baseline/<lane>.json`, relative to the root.
pub fn baseline_path(lane: &str) -> String {
    format!("kpi/baseline/{lane}.json")
}

/// The variants of `spindle.kpi_<lane>.Figure`, in the order its generated schema lists them.
pub fn variants(paths: &Paths, lane: &str) -> Result<Vec<String>> {
    let path = paths.schema(lane);
    let text = fs::read_to_string(&path)
        .with_context(|| format!("lane {lane} has no enum: {}", path.display()))?;
    let schema: Value =
        serde_json::from_str(&text).with_context(|| format!("{} is not JSON", path.display()))?;
    let enumeration = schema
        .get("$defs")
        .and_then(|defs| defs.get(format!("spindle.kpi_{lane}.Figure")))
        .and_then(|def| def.get("enum"))
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("{} holds no enum spindle.kpi_{lane}.Figure", path.display()))?;
    enumeration
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| anyhow!("{}: a variant that is not a string", path.display()))
        })
        .collect()
}

/// Every lane enum of the workspace: lane name to its variants.
pub fn lanes(paths: &Paths) -> Result<BTreeMap<String, Vec<String>>> {
    let dir = paths.root.join(SCHEMAS);
    let mut lanes = BTreeMap::new();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(lanes),
        Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
    };
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(lane) = name
            .strip_prefix("spindle.kpi_")
            .and_then(|n| n.strip_suffix(".Figure.schema.json"))
        {
            lanes.insert(lane.to_owned(), variants(paths, lane)?);
        }
    }
    Ok(lanes)
}

/// The lane whose enum holds `id`.
pub fn lane_of(paths: &Paths, id: &str) -> Result<Option<String>> {
    Ok(lanes(paths)?
        .into_iter()
        .find(|(_, variants)| variants.iter().any(|v| v == id))
        .map(|(lane, _)| lane))
}

/// The name of a lane, as its catalogue writes it.
pub fn lane_name(lane: &Lane) -> &'static str {
    match lane {
        Lane::Artefact => "artefact",
        Lane::Build => "build",
        Lane::Ci => "ci",
        Lane::Docs => "docs",
        Lane::Runtime => "runtime",
        Lane::Test => "test",
    }
}

/// The lane a name gives.
pub fn parse_lane(name: &str) -> Result<Lane> {
    Ok(match name {
        "artefact" => Lane::Artefact,
        "build" => Lane::Build,
        "ci" => Lane::Ci,
        "docs" => Lane::Docs,
        "runtime" => Lane::Runtime,
        "test" => Lane::Test,
        other => bail!("lane {other} is none of artefact, build, ci, docs, runtime, test"),
    })
}

/// The name of a job, as its catalogue writes it.
pub fn job_name(job: &Job) -> &'static str {
    match job {
        Job::Docs => "docs",
        Job::Gate => "gate",
        Job::Macos => "macos",
        Job::Postgres => "postgres",
        Job::Release => "release",
        Job::ReleaseImage => "release-image",
    }
}

/// The name of a direction: `lower` or `higher` is better.
pub fn direction_name(better: &Direction) -> &'static str {
    match better {
        Direction::Lower => "lower",
        Direction::Higher => "higher",
    }
}

/// The job a name gives, or an error naming the jobs.
pub fn parse_job(name: &str) -> Result<Job> {
    Ok(match name {
        "docs" => Job::Docs,
        "gate" => Job::Gate,
        "macos" => Job::Macos,
        "postgres" => Job::Postgres,
        "release" => Job::Release,
        "release-image" => Job::ReleaseImage,
        other => {
            bail!("job {other} is none of docs, gate, macos, postgres, release, release-image")
        }
    })
}

/// How much worse `value` is than `base` in the direction of `better`: negative is better. In
/// i128, so no two i64 values overflow it.
pub fn worse_by(value: i64, base: i64, better: &Direction) -> i128 {
    let (value, base) = (i128::from(value), i128::from(base));
    match better {
        Direction::Lower => value - base,
        Direction::Higher => base - value,
    }
}

/// The band of a figure: the wider of `percent` of the baseline value, rounded up to a whole
/// unit, and `absolute` (`ratchet.specification.Tolerance`). In i128: `|i64::MIN| * i64::MAX`
/// is below 2^126.
pub fn band(base: i64, (percent, absolute): (i64, i64)) -> i128 {
    let relative = (i128::from(base).abs() * i128::from(percent) + 99) / 100;
    relative.max(i128::from(absolute))
}

/// An integer figure value.
pub fn integer(n: &serde_json::Number, what: &str) -> Result<i64> {
    n.as_i64()
        .ok_or_else(|| anyhow!("{what}: {n} is not an integer"))
}

/// The catalogue of `lane`, or an empty one when its file does not exist.
pub fn read_catalogue(paths: &Paths, lane: &str) -> Result<Option<KpiCatalogue>> {
    let path = paths.catalogue(lane);
    match fs::read_to_string(&path) {
        Ok(text) => parse_catalogue(&text, &catalogue_path(lane)).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

pub fn parse_catalogue(text: &str, what: &str) -> Result<KpiCatalogue> {
    let catalogue: KpiCatalogue = serde_json::from_str(text)
        .with_context(|| format!("{what} is no spindle.kpi.KpiCatalogue"))?;
    for kpi in &catalogue.figures {
        tolerance(&kpi.tolerance, &format!("{what}: {}", kpi.id.0))?;
    }
    Ok(catalogue)
}

/// The baseline of `lane`, or `None` when its file does not exist.
pub fn read_baseline(paths: &Paths, lane: &str) -> Result<Option<KpiBaseline>> {
    let path = paths.baseline(lane);
    match fs::read_to_string(&path) {
        Ok(text) => parse_baseline(&text, &baseline_path(lane)).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// A baseline, its values integers and each spread with `runs >= 1` and `min <= median <= max`.
pub fn parse_baseline(text: &str, what: &str) -> Result<KpiBaseline> {
    let baseline: KpiBaseline = serde_json::from_str(text)
        .with_context(|| format!("{what} is no spindle.kpi.KpiBaseline"))?;
    for entry in &baseline.figures {
        let id = &entry.id.0;
        integer(&entry.value, &format!("{what}: {id}"))?;
        if let spindle_kpi_api::EssPresence::Present(spread) = &entry.spread {
            spread_holds(spread).with_context(|| format!("{what}: {id}"))?;
        }
    }
    Ok(baseline)
}

fn spread_holds(spread: &Spread) -> Result<()> {
    let runs = integer(&spread.runs, "spread runs")?;
    let min = integer(&spread.min, "spread min")?;
    let median = integer(&spread.median, "spread median")?;
    let max = integer(&spread.max, "spread max")?;
    if runs < 1 {
        bail!("a spread of {runs} runs: runs >= 1 does not hold");
    }
    if !(min <= median && median <= max) {
        bail!(
            "a spread with min {min}, median {median}, max {max}: min <= median <= max does not hold"
        );
    }
    Ok(())
}

/// A tolerance as (percent, absolute), each 0 when absent.
pub fn tolerance(tolerance: &Tolerance, what: &str) -> Result<(i64, i64)> {
    let part = |p: &spindle_kpi_api::EssPresence<serde_json::Number>, field: &str| match p {
        spindle_kpi_api::EssPresence::Present(n) => {
            let v = integer(n, &format!("{what}: tolerance {field}"))?;
            if v < 0 {
                bail!("{what}: tolerance {field} {v} is negative");
            }
            Ok(v)
        }
        spindle_kpi_api::EssPresence::Absent => Ok(0),
    };
    Ok((
        part(&tolerance.percent, "percent")?,
        part(&tolerance.absolute, "absolute")?,
    ))
}

/// The entry of `id` in a baseline.
pub fn entry<'a>(baseline: &'a KpiBaseline, id: &str) -> Option<&'a BaselineEntry> {
    baseline
        .figures
        .iter()
        .map(AsRef::as_ref)
        .find(|e| e.id.0 == id)
}

/// Every measurement in the directory, by the id it holds. A directory that does not exist holds none.
pub fn read_measured(dir: &Path) -> Result<BTreeMap<String, Measurement>> {
    let mut measured = BTreeMap::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(measured),
        Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
    };
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "json")
            || path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        {
            continue;
        }
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let m: Measurement = serde_json::from_str(&text)
            .with_context(|| format!("{} is no spindle.kpi.Measurement", path.display()))?;
        integer(&m.value, &path.display().to_string())?;
        measured.insert(m.id.0.clone(), m);
    }
    Ok(measured)
}

/// Runs git in the root and answers its trimmed output, or `None` when git exits non-zero.
pub fn git(root: &Path, args: &[&str]) -> Result<Option<String>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .context("running git")?;
    if !out.status.success() {
        return Ok(None);
    }
    Ok(Some(
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_owned(),
    ))
}

/// The commit `HEAD` of the root.
pub fn head(root: &Path) -> Result<String> {
    git(root, &["rev-parse", "HEAD"])?
        .ok_or_else(|| anyhow!("git rev-parse HEAD failed in {}", root.display()))
}

/// The CI run, `GITHUB_RUN_ID`, when set.
pub fn ci_run() -> Option<String> {
    std::env::var("GITHUB_RUN_ID")
        .ok()
        .filter(|s| !s.is_empty())
}

/// Writes `text` to `path` through a temporary file in its directory and a rename.
pub fn write_atomically(path: &Path, text: &str) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| anyhow!("{} has no directory", path.display()))?;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let name = path
        .file_name()
        .ok_or_else(|| anyhow!("{} has no file name", path.display()))?
        .to_string_lossy();
    let temporary = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&temporary, text).with_context(|| format!("writing {}", temporary.display()))?;
    fs::rename(&temporary, path)
        .with_context(|| format!("renaming {} to {}", temporary.display(), path.display()))
}
