//! `record`: the one way a measurement is written.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use spindle_kpi_api::{EssPresence, KpiId, Measurement};

use crate::{Paths, ci_run, head, lane_of, write_atomically};

/// Records `value` for the figure `id` of the workspace at `root` into `target/kpi/measured/<id>.json`,
/// with the commit `HEAD` and the CI run `GITHUB_RUN_ID` when set. Refuses an id no lane enum holds.
pub fn record(root: &Path, id: &str, value: i64) -> Result<PathBuf> {
    record_in(&Paths::new(root), id, value)
}

/// [`record`] into the measurement directory of `paths`.
pub fn record_in(paths: &Paths, id: &str, value: i64) -> Result<PathBuf> {
    if lane_of(paths, id)?.is_none() {
        bail!("{id} is a variant of no lane enum spindle.kpi_<lane>.Figure");
    }
    if id.contains(['/', '\\']) || id.starts_with('.') {
        bail!("{id} is no file name");
    }
    let measurement = Measurement {
        commit: head(&paths.root)?,
        id: Box::new(KpiId(id.to_owned())),
        run: ci_run().map_or(EssPresence::Absent, EssPresence::Present),
        value: value.into(),
    };
    let path = paths.measured.join(format!("{id}.json"));
    let text = serde_json::to_string_pretty(&measurement).context("serialising the measurement")?;
    write_atomically(&path, &format!("{text}\n"))?;
    Ok(path)
}

/// The one integer a file holds.
pub fn integer_of(file: &Path) -> Result<i64> {
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    text.trim()
        .parse()
        .map_err(|_| anyhow!("{} holds no integer: {:?}", file.display(), text.trim()))
}

/// The bytes of the files, a directory summed over every file under it.
pub fn bytes_of(paths: &[PathBuf]) -> Result<i64> {
    fn add(a: u64, b: u64) -> Result<u64> {
        a.checked_add(b)
            .ok_or_else(|| anyhow!("the byte count is over u64"))
    }
    fn size(path: &Path) -> Result<u64> {
        let meta = fs::symlink_metadata(path)
            .with_context(|| format!("{} does not exist", path.display()))?;
        if meta.is_dir() {
            let mut sum = 0;
            for entry in
                fs::read_dir(path).with_context(|| format!("reading {}", path.display()))?
            {
                sum = add(sum, size(&entry?.path())?)?;
            }
            Ok(sum)
        } else {
            Ok(meta.len())
        }
    }
    let mut sum: u64 = 0;
    for path in paths {
        sum = add(sum, size(path)?)?;
    }
    i64::try_from(sum).context("the byte count is over i64")
}
