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
                json!({ "percent": 25, "absolute": 1 }),
            ),
        ],
    );
    tree.commit("lane");
    let catalogue_before = tree.read("ess/kpi/test.json");
    tree.write("runs.txt", "r1 100\nr2 110\nr3 90\n\nr4 105\nr5 120\n");
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "runs.txt"], &[])
        .ok();
    // Sorted 90 100 105 110 120: median 105, ceil(100 * 15 / 105) = 15 %.
    assert_eq!(
        baseline_entry(&tree, "test", "s.a"),
        json!({ "id": "s.a", "value": 105, "spread": {
            "runs": 5, "median": 105, "min": 90, "max": 120, "first_run": "r1", "last_run": "r5" } })
    );
    assert_eq!(
        tolerance(&tree, "test", "s.a"),
        json!({ "percent": 15, "absolute": 1 })
    );
    assert_eq!(tolerance(&tree, "test", "t.a"), json!({ "absolute": 0 }));
    // Only the tolerance of the seeded figure changed in the catalogue's text.
    let after = tree.read("ess/kpi/test.json");
    let head = catalogue_before.find("\"s.a\"").unwrap();
    assert_eq!(after[..head], catalogue_before[..head]);

    // A wider band, refused without AUTHORIZED_BY and nothing written.
    let baseline_before = tree.read("kpi/baseline/test.json");
    let catalogue_before = tree.read("ess/kpi/test.json");
    tree.write("wide.txt", "w1 50\nw2 105\nw3 160\n");
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "wide.txt"], &[])
        .refused()
        .says("AUTHORIZED_BY");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before);
    // A worse median, refused too.
    tree.write("worse.txt", "x1 200\nx2 200\nx3 200\n");
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "worse.txt"], &[])
        .refused()
        .says("AUTHORIZED_BY");
    assert_eq!(tree.read("kpi/baseline/test.json"), baseline_before);

    // With it: ceil(100 * 55 / 105) = 53 %.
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
        json!({ "percent": 53, "absolute": 1 })
    );

    // An exact figure is not seeded; a malformed runs file is refused.
    tree.kpi(&["seed", "--figure", "t.a", "--runs", "runs.txt"], &[])
        .refused();
    tree.write("bad.txt", "r1\n");
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "bad.txt"], &[])
        .refused();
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
