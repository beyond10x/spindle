use serde_json::{Value, json};

use crate::support::{Tree, entry, figure};

/// The baseline entry of `id` in `kpi/baseline/<lane>.json`.
fn baseline_entry(tree: &Tree, lane: &str, id: &str) -> Value {
    let baseline = tree.json(&format!("kpi/baseline/{lane}.json"));
    baseline["figures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

fn tolerance(tree: &Tree, lane: &str, id: &str) -> Value {
    let catalogue = tree.json(&format!("ess/kpi/{lane}.json"));
    catalogue["figures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()["tolerance"]
        .clone()
}

/// Ports `website/ux/core/ratchet.test.ts:41`.
#[test]
fn take_writes_improvements_and_a_worse_value_only_with_authorized_by() {
    let tree = Tree::new("take");
    tree.lane("test", &["t.a", "t.b", "s.a"]);
    tree.catalogue(
        "test",
        vec![
            figure("t.a", "test", "lower", "exact", json!({ "absolute": 0 })),
            figure("t.b", "test", "lower", "exact", json!({ "absolute": 0 })),
            figure("s.a", "test", "lower", "sampled", json!({ "percent": 10 })),
        ],
    );
    tree.baseline(
        "test",
        vec![entry("t.a", 2), entry("t.b", 2), entry("s.a", 100)],
    );
    let old = tree.commit("baseline");
    tree.record("t.a", 1);
    tree.record("t.b", 9);
    tree.record("s.a", 50);

    tree.kpi(&["take", "--lane", "test"], &[]).ok().says("t.b");
    assert_eq!(
        baseline_entry(&tree, "test", "t.a"),
        json!({ "id": "t.a", "value": 1 })
    );
    assert_eq!(
        baseline_entry(&tree, "test", "t.b"),
        json!({ "id": "t.b", "value": 2 })
    );
    // A sampled figure is not taken: kpi:seed writes it.
    assert_eq!(
        baseline_entry(&tree, "test", "s.a"),
        json!({ "id": "s.a", "value": 100 })
    );

    tree.kpi(
        &["take", "--lane", "test", "--authorized-by", "R-01/decision"],
        &[],
    )
    .ok();
    assert_eq!(
        baseline_entry(&tree, "test", "t.b"),
        json!({ "id": "t.b", "value": 9, "authorized_by": "R-01/decision" })
    );
    assert_eq!(
        baseline_entry(&tree, "test", "t.a"),
        json!({ "id": "t.a", "value": 1 })
    );
    tree.kpi(
        &[
            "check",
            "--job",
            "gate",
            "--lane",
            "test",
            "--against",
            &old,
        ],
        &[],
    )
    .ok();
}

/// 20 runs `r1`..`r20` whose median is 100 and max 120; the first run's value is `low`, the lowest.
fn twenty_runs(low: i64) -> String {
    let values = [
        low, 95, 95, 98, 98, 99, 99, 100, 100, 100, 100, 100, 100, 101, 101, 102, 102, 105, 110,
        120,
    ];
    values
        .iter()
        .enumerate()
        .map(|(n, v)| format!("r{} {v}\n", n + 1))
        .collect()
}

/// story:kpi-sampled-band-holds-runner-spread D3: the band is
/// `ceil(150 * max(max - median, median - min) / median)` of at least 20 runs.
#[test]
fn seed_sets_median_spread_and_band() {
    let tree = Tree::new("seed");
    tree.lane("test", &["t.a", "s.a"]);
    tree.catalogue(
        "test",
        vec![
            figure("t.a", "test", "lower", "exact", json!({ "absolute": 0 })),
            figure(
                "s.a",
                "test",
                "lower",
                "sampled",
                json!({ "percent": 30, "absolute": 1 }),
            ),
        ],
    );
    tree.commit("lane");
    let catalogue_before = tree.read("ess/kpi/test.json");
    tree.write("runs.txt", &twenty_runs(90).replace("r4 ", "\nr4 "));
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "runs.txt"], &[])
        .ok();
    // Median 100, max 120, min 90: ceil(150 * 20 / 100) = 30 %.
    assert_eq!(
        baseline_entry(&tree, "test", "s.a"),
        json!({ "id": "s.a", "value": 100, "spread": {
            "runs": 20, "median": 100, "min": 90, "max": 120, "first_run": "r1", "last_run": "r20" } })
    );
    assert_eq!(
        tolerance(&tree, "test", "s.a"),
        json!({ "percent": 30, "absolute": 1 })
    );
    assert_eq!(tolerance(&tree, "test", "t.a"), json!({ "absolute": 0 }));
    // Only the tolerance of the seeded figure changed in the catalogue's text.
    let after = tree.read("ess/kpi/test.json");
    let head = catalogue_before.find("\"s.a\"").unwrap();
    assert_eq!(after[..head], catalogue_before[..head]);

    // A wider band, refused without AUTHORIZED_BY and nothing written.
    let baseline_before = tree.read("kpi/baseline/test.json");
    let catalogue_before = tree.read("ess/kpi/test.json");
    tree.write("wide.txt", &twenty_runs(60));
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "wide.txt"], &[])
        .refused()
        .says("AUTHORIZED_BY");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before);
    // A worse median, refused too.
    tree.write("worse.txt", &"x 200\n".repeat(20));
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "worse.txt"], &[])
        .refused()
        .says("AUTHORIZED_BY");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);

    // With it: the same 20 lines with min 60, ceil(150 * 40 / 100) = 60 %.
    tree.kpi(
        &[
            "seed",
            "--figure",
            "s.a",
            "--runs",
            "wide.txt",
            "--authorized-by",
            "D-9",
        ],
        &[],
    )
    .ok();
    assert_eq!(
        baseline_entry(&tree, "test", "s.a")["authorized_by"],
        json!("D-9")
    );
    assert_eq!(
        tolerance(&tree, "test", "s.a"),
        json!({ "percent": 60, "absolute": 1 })
    );

    // 19 runs are refused, naming 20, and nothing is written, with or without a decision.
    let baseline_before = tree.read("kpi/baseline/test.json");
    let catalogue_before = tree.read("ess/kpi/test.json");
    let nineteen: String = twenty_runs(90)
        .lines()
        .skip(1)
        .map(|l| format!("{l}\n"))
        .collect();
    tree.write("nineteen.txt", &nineteen);
    for decision in [&[][..], &["--authorized-by", "D-10"][..]] {
        let mut args = vec!["seed", "--figure", "s.a", "--runs", "nineteen.txt"];
        args.extend(decision);
        tree.kpi(&args, &[])
            .refused()
            .says("19 runs")
            .says("20 runs");
        assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);
        assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before);
    }

    // An exact figure is not seeded; a malformed runs file is refused.
    tree.kpi(&["seed", "--figure", "t.a", "--runs", "runs.txt"], &[])
        .refused();
    tree.write("bad.txt", "r1\n");
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "bad.txt"], &[])
        .refused();
}

/// story:kpi-sampled-band-holds-runner-spread Why § 3: the 99 Gate test-step times of
/// 2026-11-28 04:53 to 2026-11-30 11:02 UTC, in run order. A band seeded from each 20 consecutive
/// runs holds the next run under the rule; the old rule (factor 100) left 4 of 79 outside. No time
/// is asserted.
#[test]
fn the_band_of_twenty_runs_holds_the_next_run_of_the_step_history() {
    use spindle_kpi::baseline::{BAND_FACTOR, MIN_RUNS, band_percent, spread_of};
    let history: Vec<i64> = include_str!("../samples/step-history-ms.txt")
        .lines()
        .map(|l| l.trim().parse().unwrap())
        .collect();
    assert_eq!(history.len(), 99);
    assert_eq!(MIN_RUNS, 20);
    // The history holds every factor from 125 up (adversary U2-r1 F4): the factor itself is held.
    assert_eq!(BAND_FACTOR, 150, "the rule's factor, D3");
    let outside = |factor: i64| {
        let mut out = 0;
        for (at, next) in history.iter().enumerate().skip(MIN_RUNS) {
            let (median, min, max) = spread_of(&history[at - MIN_RUNS..at]).unwrap();
            let percent = band_percent(median, min, max, factor).unwrap();
            let band = spindle_kpi::band(median, (percent, 0));
            if (i128::from(*next) - i128::from(median)).abs() > band {
                out += 1;
            }
        }
        out
    };
    assert_eq!(history.len() - MIN_RUNS, 79);
    assert_eq!(outside(100), 4, "the old rule");
    assert_eq!(outside(BAND_FACTOR), 0, "the rule, factor {BAND_FACTOR}");
}

/// A lane `test` for `reband`: `s.a` the step's committed seed at the band of 18336e24e, `s.b` a
/// spread whose rule gives a narrower band than its catalogue's, `s.c` no spread, `s.d` 19 runs,
/// `t.a` exact.
fn reband_tree(name: &str) -> Tree {
    let spread = |runs: i64, median: i64, min: i64, max: i64| json!({ "runs": runs, "median": median, "min": min, "max": max, "first_run": "a", "last_run": "b" });
    let tree = Tree::new(name);
    tree.lane("test", &["t.a", "s.a", "s.b", "s.c", "s.d"]);
    tree.catalogue(
        "test",
        vec![
            figure("t.a", "test", "lower", "exact", json!({ "absolute": 0 })),
            figure("s.a", "test", "lower", "sampled", json!({ "percent": 27 })),
            figure(
                "s.b",
                "test",
                "lower",
                "sampled",
                json!({ "percent": 50, "absolute": 3 }),
            ),
            figure("s.c", "test", "lower", "sampled", json!({ "percent": 10 })),
            figure("s.d", "test", "lower", "sampled", json!({ "percent": 10 })),
        ],
    );
    tree.baseline(
        "test",
        vec![
            entry("t.a", 5),
            json!({ "id": "s.a", "value": 76299, "spread": spread(20, 76299, 67520, 96458) }),
            json!({ "id": "s.b", "value": 100, "authorized_by": "D-1", "spread": spread(20, 100, 90, 120) }),
            entry("s.c", 100),
            json!({ "id": "s.d", "value": 100, "spread": spread(19, 100, 99, 101) }),
        ],
    );
    tree.commit("lane");
    tree
}

/// story:kpi-sampled-band-holds-runner-spread D4: `reband` applies the rule to the committed
/// spread; a wider band only with a decision, which it writes into the baseline entry.
#[test]
fn reband_widens_the_step_to_the_rule_under_a_decision_it_writes() {
    let tree = reband_tree("reband-wider");
    let baseline_before = tree.read("kpi/baseline/test.json");
    let catalogue_before = tree.read("ess/kpi/test.json");
    let entry_before = baseline_entry(&tree, "test", "s.a");

    tree.kpi(&["reband", "--figure", "s.a"], &[])
        .refused()
        .says("AUTHORIZED_BY")
        .says("40 %");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before);

    tree.kpi(
        &["reband", "--figure", "s.a", "--authorized-by", "D-9"],
        &[],
    )
    .ok()
    .says("27 % to 40 %");
    // ceil(150 * max(96458 - 76299, 76299 - 67520) / 76299) = ceil(39.63) = 40.
    let after = baseline_entry(&tree, "test", "s.a");
    assert_eq!(after["authorized_by"], json!("D-9"));
    assert_eq!(after["value"], entry_before["value"]);
    assert_eq!(after["spread"], entry_before["spread"]);
    // In the catalogue only that entry's tolerance changed, byte for byte.
    assert_eq!(
        tree.read("ess/kpi/test.json"),
        catalogue_before.replacen(
            "\"tolerance\": {\n        \"percent\": 27\n      }",
            "\"tolerance\": { \"percent\": 40 }",
            1
        )
    );
    // Every other baseline entry is as it was.
    let others = |text: &str| {
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["figures"]
            .as_array_mut()
            .unwrap()
            .retain(|e| e["id"] != "s.a");
        v
    };
    assert_eq!(
        others(&tree.read("kpi/baseline/test.json")),
        others(&baseline_before)
    );

    // Run again, it is at the rule: nothing changes.
    let baseline_now = tree.read("kpi/baseline/test.json");
    let catalogue_now = tree.read("ess/kpi/test.json");
    tree.kpi(&["reband", "--figure", "s.a"], &[]).ok();
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_now);
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_now);
}

/// `check` takes an `authorized_by` the compared entry carries already as no decision
/// (`rules.rs`, `widened`), so `seed` and `reband` refuse to write one, naming why, and write
/// nothing (adversary U2-r1 F1).
#[test]
fn seed_and_reband_refuse_a_decision_the_entry_already_carries() {
    let tree = reband_tree("carried");
    tree.kpi(
        &["reband", "--figure", "s.a", "--authorized-by", "D-9"],
        &[],
    )
    .ok();
    tree.commit("rebanded under D-9");

    // s.b carries D-1; its spread now gives 45 %, wider than the catalogue's 30 %.
    let mut catalogue: serde_json::Value = tree.json("ess/kpi/test.json");
    for kpi in catalogue["figures"].as_array_mut().unwrap() {
        if kpi["id"] == "s.b" {
            kpi["tolerance"] = json!({ "percent": 30 });
        }
    }
    tree.write_json("ess/kpi/test.json", &catalogue);
    tree.commit("s.b at 30 %");
    let catalogue_before_b = tree.read("ess/kpi/test.json");
    // ...with min 70: ceil(150 * 30 / 100) = 45 %.
    let mut baseline: serde_json::Value = tree.json("kpi/baseline/test.json");
    for e in baseline["figures"].as_array_mut().unwrap() {
        if e["id"] == "s.b" {
            e["spread"]["min"] = json!(70);
        }
    }
    tree.write_json("kpi/baseline/test.json", &baseline);
    tree.commit("s.b spread to min 70");
    let baseline_before_b = tree.read("kpi/baseline/test.json");
    tree.kpi(
        &["reband", "--figure", "s.b", "--authorized-by", "D-1"],
        &[],
    )
    .refused()
    .says("already carries D-1");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before_b);
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before_b);
    // A new decision widens it.
    tree.kpi(
        &["reband", "--figure", "s.b", "--authorized-by", "D-2"],
        &[],
    )
    .ok()
    .says("30 % to 45 %");

    // seed: a worse median of s.a under the D-9 the entry carries is refused, nothing written.
    let baseline_before = tree.read("kpi/baseline/test.json");
    let catalogue_before = tree.read("ess/kpi/test.json");
    tree.write("worse.txt", &"x 90000\n".repeat(20));
    tree.kpi(
        &[
            "seed",
            "--figure",
            "s.a",
            "--runs",
            "worse.txt",
            "--authorized-by",
            "D-9",
        ],
        &[],
    )
    .refused()
    .says("already carries D-9");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before);
    tree.kpi(
        &[
            "seed",
            "--figure",
            "s.a",
            "--runs",
            "worse.txt",
            "--authorized-by",
            "D-10",
        ],
        &[],
    )
    .ok();
}

#[test]
fn reband_narrows_without_a_decision_and_refuses_what_has_no_spread_of_twenty() {
    let tree = reband_tree("reband-narrower");
    let baseline_before = tree.read("kpi/baseline/test.json");
    // s.b: ceil(150 * 20 / 100) = 30 %, narrower than 50 %: no decision needed, the absolute kept,
    // and the entry's own authorized_by stays.
    tree.kpi(&["reband", "--figure", "s.b"], &[])
        .ok()
        .says("50 % to 30 %");
    assert_eq!(
        tolerance(&tree, "test", "s.b"),
        json!({ "percent": 30, "absolute": 3 })
    );
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);
    assert_eq!(
        baseline_entry(&tree, "test", "s.b")["authorized_by"],
        json!("D-1")
    );

    let catalogue_before = tree.read("ess/kpi/test.json");
    for (figure, says) in [
        ("t.a", "exact"),
        ("s.c", "no spread"),
        ("s.d", "20 runs"),
        ("s.x", "no lane"),
    ] {
        tree.kpi(
            &["reband", "--figure", figure, "--authorized-by", "D-9"],
            &[],
        )
        .refused()
        .says(says);
        assert_eq!(
            tree.read("kpi/baseline/test.json"),
            baseline_before,
            "{figure}"
        );
        assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before, "{figure}");
    }
}

#[test]
fn measurements_of_another_commit_are_taken_with_commit() {
    let tree = Tree::new("another-commit");
    tree.lane("test", &["t.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "t.a",
            "test",
            "lower",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    let run_commit = tree.commit("the run's commit");
    tree.record("t.a", 7);
    // As an artifact downloaded from a run, into a directory of its own.
    std::fs::rename(
        tree.path("target/kpi/measured"),
        tree.path("target/downloaded"),
    )
    .unwrap();
    tree.commit("a later local commit");

    let take = |commit: Option<&str>| {
        let mut args = vec!["take", "--lane", "test", "--measured", "target/downloaded"];
        if let Some(c) = commit {
            args.extend(["--commit", c]);
        }
        tree.kpi(&args, &[])
    };
    take(None).refused().says("stale");
    assert!(!tree.path("kpi/baseline/test.json").exists());
    // On a lane without a baseline file, take creates it.
    take(Some(&run_commit)).ok();
    assert_eq!(
        tree.json("kpi/baseline/test.json"),
        json!({ "lane": "test", "figures": [{ "id": "t.a", "value": 7 }] })
    );

    let check = |commit: Option<&str>| {
        let mut args = vec![
            "check",
            "--job",
            "gate",
            "--lane",
            "test",
            "--against",
            "none",
            "--measured",
            "target/downloaded",
        ];
        if let Some(c) = commit {
            args.extend(["--commit", c]);
        }
        tree.kpi(&args, &[])
    };
    check(Some(&run_commit)).ok();
    check(None).fails(&[("stale", "t.a")]);
}
