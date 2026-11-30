//! The packages of a `Cargo.lock` (`story:kpi-build-figures` D5): its `[[package]]` entries, and
//! the names held by more than one of them. A name with three versions counts once. The lock is
//! read as TOML, never as lines, and refused when an entry cannot be counted.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, anyhow, bail};
use toml::Value;

/// The entries of a lock and the names it holds more than once, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    pub packages: i64,
    pub duplicates: Vec<String>,
}

/// Counts the `[[package]]` entries of a `Cargo.lock`. Refuses a document that is not TOML, one
/// with no `[[package]]` entry, an entry without its name or version, and the same name, version
/// and source listed twice. A name listed with two versions, or one version from two sources, is
/// held more than once.
pub fn counts(text: &str, what: &str) -> Result<Counts> {
    let lock: toml::Table = text
        .parse()
        .with_context(|| format!("{what} is not TOML"))?;
    let entries = lock
        .get("package")
        .and_then(Value::as_array)
        .filter(|entries| !entries.is_empty())
        .ok_or_else(|| anyhow!("{what} has no [[package]] entry: no Cargo.lock"))?;
    let mut seen = BTreeSet::new();
    let mut held: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        let n = index + 1;
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("{what}: package {n} has no name"))?;
        let version = entry
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("{what}: package {n} ({name}) has no version"))?;
        let source = entry.get("source").and_then(Value::as_str).unwrap_or("");
        if !seen.insert((name, version, source)) {
            bail!("{what}: {name} {version} is listed twice");
        }
        *held.entry(name).or_default() += 1;
    }
    let duplicates = held
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name.to_owned())
        .collect();
    Ok(Counts {
        packages: i64::try_from(entries.len()).context("too many packages")?,
        duplicates,
    })
}
