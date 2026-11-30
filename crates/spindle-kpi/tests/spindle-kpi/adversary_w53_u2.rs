//! The adversary's cases of `story:kpi-sampled-band-holds-runner-spread` (wave 53, unit U2): a
//! `reband` under a decision the entry already carries, which `check --against` the revision it
//! started from then refuses; the acceptance line that every committed sampled band equals the
//! rule of its committed spread of at least 20 runs; and the integer edges of the rule.

use serde_json::{Value, json};
use spindle_kpi::baseline::{BAND_FACTOR, MIN_RUNS, band_percent, spread_of};

use crate::support::{Tree, figure};

/// `reband --authorized-by D` widens a band and writes `D` into the entry even when the entry
/// carries `D` already. `widened` (`rules.rs:433-437`) accepts only a decision the compared entry
/// does not carry, so the tree `reband` leaves is refused by `check --against` the revision it
/// started from. This is `ci.macos.wall_ms` of this unit: at its base eef354d72 the entry carries
/// `approval-record:wave53-approval` at 40 %, and `reband` wrote 59 % under the same id. Whatever
/// `reband` answers, refusing or writing, its result must pass the check against its own start.
#[test]
fn adv_w53_u2_reband_under_the_decision_the_entry_already_carries_passes_check_against_its_start() {
    let tree = Tree::new("adv-w53-u2-carried");
    tree.lane("test", &["s.m"]);
    tree.catalogue(
        "test",
        vec![figure(
            "s.m",
            "test",
            "lower",
            "sampled",
            json!({ "percent": 40 }),
        )],
    );
    tree.baseline(
        "test",
        vec![json!({
            "id": "s.m",
            "value": 266000,
            "authorized_by": "approval-record:wave53-approval",
            "spread": { "runs": 31, "median": 266000, "min": 169000, "max": 370000,
                        "first_run": "a", "last_run": "b" }
        })],
    );
    let base = tree.commit("macOS as at eef354d72");
    let reband = tree.kpi(
        &[
            "reband",
            "--figure",
            "s.m",
            "--authorized-by",
            "approval-record:wave53-approval",
        ],
        &[],
    );
    tree.commit("reband");
    // A measurement of the figure, so the check compares the baseline and is not refused for an
    // empty measurement directory (story:kpi-take-refuses-an-empty-measurement).
    tree.record("s.m", 266000);
    let check = tree.kpi(
        &[
            "check",
            "--job",
            "gate",
            "--lane",
            "test",
            "--against",
            &base,
        ],
        &[],
    );
    assert!(
        !check
            .violations()
            .contains(&("baseline-worse-without-decision".into(), "s.m".into())),
        "reband answered:\n{}\nand check --against its start answered:\n{}",
        reband.text(),
        check.text()
    );
    assert_ne!(
        check.code(),
        2,
        "check --against its start was refused:\n{}",
        check.text()
    );
}

/// A file of the workspace root, two levels above this crate.
fn workspace(rel: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// The story's acceptance: "every committed percent equals ceil(150 × max(max − median, median −
/// min) / median) of its committed spread", and no spread holds fewer than 20 runs. Nothing else in
/// the suite reads the committed bands against their spreads, so a band edited by hand, or a seed
/// left at the old rule, passes every other step.
#[test]
fn adv_w53_u2_every_committed_sampled_band_is_the_rule_of_its_spread_of_twenty_runs() {
    let lanes = ["artefact", "build", "ci", "docs", "runtime", "test"];
    let mut sampled = 0;
    let mut off = Vec::new();
    for lane in lanes {
        let catalogue = workspace(&format!("ess/kpi/{lane}.json"));
        let baseline = workspace(&format!("kpi/baseline/{lane}.json"));
        for kpi in catalogue["figures"].as_array().unwrap() {
            if kpi["kind"] != "sampled" {
                continue;
            }
            sampled += 1;
            let id = kpi["id"].as_str().unwrap();
            let percent = kpi["tolerance"]["percent"].as_i64();
            let spread = baseline["figures"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id)
                .map(|e| e["spread"].clone())
                .unwrap_or(Value::Null);
            if spread.is_null() {
                off.push(format!("{id}: no spread"));
                continue;
            }
            let n = |k: &str| spread[k].as_i64().unwrap();
            let rule = band_percent(n("median"), n("min"), n("max"), BAND_FACTOR).unwrap();
            if n("runs") < MIN_RUNS as i64 {
                off.push(format!("{id}: a spread of {} runs", n("runs")));
            }
            if percent != Some(rule) {
                off.push(format!("{id}: percent {percent:?}, the rule gives {rule}"));
            }
        }
    }
    assert_eq!(sampled, 9, "the story names nine sampled figures");
    assert!(
        off.is_empty(),
        "committed sampled bands off the rule:\n{}",
        off.join("\n")
    );
}

/// The integer edges of the rule: max == min, a median of 0 or below, an even count, i64's ends.
/// The rule's band is never narrower than the old one's, and every run of the seed lies inside the
/// band `check` computes from it; at i64's ends it answers a band or an error, never a panic.
#[test]
fn adv_w53_u2_the_rule_at_its_integer_edges() {
    assert_eq!(band_percent(7, 7, 7, BAND_FACTOR).unwrap(), 0);
    assert!(band_percent(0, 0, 0, BAND_FACTOR).is_err());
    assert!(band_percent(-5, -9, -1, BAND_FACTOR).is_err());
    // ceil(150 * 1 / 3) = 50, ceil(150 * 1 / 7) = 22.
    assert_eq!(band_percent(3, 2, 4, BAND_FACTOR).unwrap(), 50);
    assert_eq!(band_percent(7, 6, 8, BAND_FACTOR).unwrap(), 22);
    assert_eq!(spread_of(&[1, 2]).unwrap(), (2, 1, 2));
    assert_eq!(spread_of(&[-3, -2]).unwrap(), (-2, -3, -2));
    assert_eq!(
        spread_of(&[i64::MAX, i64::MAX]).unwrap(),
        (i64::MAX, i64::MAX, i64::MAX)
    );
    assert!(spread_of(&[]).is_err());
    for (median, min, max) in [
        (i64::MAX, i64::MIN, i64::MAX),
        (1, i64::MIN, i64::MAX),
        (1, 1, i64::MAX),
        (i64::MAX, 1, i64::MAX),
    ] {
        let _ = band_percent(median, min, max, BAND_FACTOR);
    }

    // A fixed-seed walk over valid spreads.
    let mut state: u64 = 0x5eed_0053;
    let mut next = |bound: i64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        i64::try_from(state % u64::try_from(bound).unwrap()).unwrap()
    };
    for _ in 0..20_000 {
        let median = 1 + next(1_000_000);
        let min = median - next(median);
        let max = median + next(5 * median);
        let new = band_percent(median, min, max, BAND_FACTOR).unwrap();
        let old = band_percent(median, min, max, 100).unwrap();
        assert!(new >= old, "{median} {min} {max}: {new} < {old}");
        let band = spindle_kpi::band(median, (new, 0));
        assert!(
            i128::from(max - median) <= band && i128::from(median - min) <= band,
            "{median} {min} {max}: band {band}"
        );
    }
}
