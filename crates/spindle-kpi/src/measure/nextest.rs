//! The counts of a `cargo nextest list --workspace --locked --message-format json`, read after the
//! `--no-run` build (`story:kpi-test-figures` D2): a test the run's filter matches counts as run,
//! one filtered out as ignored counts as skipped. No test is run, and the count is exact.

use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;

/// The tests a list selects for the run and the tests it leaves out as ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub run: i64,
    pub skipped: i64,
}

/// Counts the test cases of a nextest list in its JSON form. Refuses a document that is not one,
/// a test case without its `filter-match` status, and a list with no test case.
pub fn counts(text: &str, what: &str) -> Result<Counts> {
    let list: Value = serde_json::from_str(text).with_context(|| format!("{what} is not JSON"))?;
    let suites = list
        .get("rust-suites")
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow!("{what} has no object rust-suites: no cargo nextest list"))?;
    let (mut run, mut skipped, mut cases) = (0i64, 0i64, 0i64);
    for (binary, suite) in suites {
        let Some(testcases) = suite.get("testcases") else {
            continue;
        };
        let testcases = testcases
            .as_object()
            .ok_or_else(|| anyhow!("{what}: the testcases of {binary} are no object"))?;
        for (name, case) in testcases {
            cases += 1;
            let matched = case.get("filter-match");
            let status = matched
                .and_then(|m| m.get("status"))
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("{what}: {binary} {name} has no filter-match status"))?;
            match status {
                "matches" => run += 1,
                "mismatch" => {
                    if matched
                        .and_then(|m| m.get("reason"))
                        .and_then(Value::as_str)
                        == Some("ignored")
                    {
                        skipped += 1;
                    }
                }
                other => bail!("{what}: {binary} {name} has the filter-match status {other}"),
            }
        }
    }
    if cases == 0 {
        bail!("{what} lists no test");
    }
    Ok(Counts { run, skipped })
}
