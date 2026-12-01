use serde_json::json;

use crate::support::{Tree, entry, figure, two_directions};

#[test]
fn equal_values_pass() {
    let tree = two_directions("equal", json!({ "absolute": 0 }), 10);
    tree.record("t.lower", 10);
    tree.record("t.higher", 10);
    let run = tree.check("test");
    run.ok();
    assert_eq!(run.violations(), vec![]);
    assert!(
        run.stdout()
            .lines()
            .last()
            .unwrap()
            .starts_with("kpi: 0 violations"),
        "{}",
        run.text()
    );
}

/// Records `lower` and `higher` and checks lane `test`.
fn holds(tree: &Tree, lower: i64, higher: i64) -> crate::support::Run {
    tree.record("t.lower", lower);
    tree.record("t.higher", higher);
    tree.check("test")
}

#[test]
fn worse_beyond_the_band_fails_and_within_it_passes() {
    // percent: 10 % of 100 is 10.
    let tree = two_directions("percent", json!({ "percent": 10 }), 100);
    holds(&tree, 110, 90).ok();
    holds(&tree, 111, 90).fails(&[("worse", "t.lower")]);
    holds(&tree, 110, 89).fails(&[("worse", "t.higher")]);
    let run = holds(&tree, 111, 89);
    run.fails(&[("worse", "t.lower"), ("worse", "t.higher")]);
    assert!(
        run.stdout()
            .lines()
            .last()
            .unwrap()
            .starts_with("kpi: 2 violations"),
        "{}",
        run.text()
    );
    for line in run
        .stdout()
        .lines()
        .filter(|l| !l.starts_with("kpi: lane "))
    {
        assert!(
            line.starts_with("kpi: "),
            "a line not of the form kpi: …: {line}"
        );
    }

    // absolute: 3 units.
    let tree = two_directions("absolute", json!({ "absolute": 3 }), 100);
    holds(&tree, 103, 97).ok();
    holds(&tree, 104, 97).fails(&[("worse", "t.lower")]);
    holds(&tree, 103, 96).fails(&[("worse", "t.higher")]);

    // Both: the wider band applies, 10 % (10) over 3 units, and 5 units over 1 % (1).
    let tree = two_directions("both-percent", json!({ "percent": 10, "absolute": 3 }), 100);
    holds(&tree, 110, 90).ok();
    holds(&tree, 111, 89).fails(&[("worse", "t.lower"), ("worse", "t.higher")]);
    let tree = two_directions("both-absolute", json!({ "percent": 1, "absolute": 5 }), 100);
    holds(&tree, 105, 95).ok();
    holds(&tree, 106, 94).fails(&[("worse", "t.lower"), ("worse", "t.higher")]);

    // percent rounded up to a whole unit: 10 % of 15 is 1.5, so 2.
    let tree = two_directions("rounded", json!({ "percent": 10 }), 15);
    holds(&tree, 17, 13).ok();
    holds(&tree, 18, 12).fails(&[("worse", "t.lower"), ("worse", "t.higher")]);
}

#[test]
fn an_exact_figure_with_a_band_is_improved_not_taken_only_past_it() {
    // 1 % of 1,000,000 is 10,000; 0.01 % better is 100 units, inside the band.
    let tree = two_directions("improved-exact-band", json!({ "percent": 1 }), 1_000_000);
    let run = holds(&tree, 999_900, 1_000_100);
    run.ok();
    assert_eq!(run.violations(), vec![]);
    // At the band's edge, 10,000 better, still inside it.
    holds(&tree, 990_000, 1_010_000).ok();
    // 2 % better is 20,000 units, past the band.
    holds(&tree, 980_000, 1_020_000).fails(&[
        ("improved-not-taken", "t.lower"),
        ("improved-not-taken", "t.higher"),
    ]);
}

#[test]
fn an_exact_figure_with_band_0_is_improved_not_taken_on_one_unit() {
    let tree = two_directions("improved-exact-0", json!({ "absolute": 0 }), 10);
    holds(&tree, 9, 10).fails(&[("improved-not-taken", "t.lower")]);
    holds(&tree, 10, 11).fails(&[("improved-not-taken", "t.higher")]);
}

#[test]
fn an_improvement_not_taken_fails() {
    // An exact figure with a band of 5 units: inside it passes, past it fails.
    let tree = two_directions("improved", json!({ "absolute": 5 }), 10);
    holds(&tree, 9, 11).ok();
    holds(&tree, 5, 15).ok();
    holds(&tree, 4, 15).fails(&[("improved-not-taken", "t.lower")]);
    holds(&tree, 5, 16).fails(&[("improved-not-taken", "t.higher")]);

    // A sampled figure, compared on CI: inside its band passes, past its lower edge fails.
    let tree = Tree::new("improved-sampled");
    tree.lane("test", &["s.lower", "s.higher"]);
    tree.catalogue(
        "test",
        vec![
            figure(
                "s.lower",
                "test",
                "lower",
                "sampled",
                json!({ "percent": 10 }),
            ),
            figure(
                "s.higher",
                "test",
                "higher",
                "sampled",
                json!({ "percent": 10 }),
            ),
        ],
    );
    tree.baseline("test", vec![entry("s.lower", 100), entry("s.higher", 100)]);
    tree.commit("sampled");
    let ci = [("GITHUB_ACTIONS", "true"), ("GITHUB_RUN_ID", "7")];
    let sampled = |lower: i64, higher: i64| {
        tree.kpi(&["record", "s.lower", &lower.to_string()], &ci)
            .ok();
        tree.kpi(&["record", "s.higher", &higher.to_string()], &ci)
            .ok();
        tree.kpi(
            &[
                "check",
                "--job",
                "gate",
                "--lane",
                "test",
                "--against",
                "none",
            ],
            &ci,
        )
    };
    sampled(95, 105).ok();
    sampled(90, 110).ok();
    sampled(89, 110).fails(&[("improved-not-taken", "s.lower")]);
    sampled(90, 111).fails(&[("improved-not-taken", "s.higher")]);
}

#[test]
fn a_missing_figure_fails_on_either_side() {
    let tree = Tree::new("missing");
    tree.lane("test", &["t.a", "t.b", "t.p"]);
    tree.lane("runtime", &["r.a"]);
    let mut postgres = figure("t.p", "test", "lower", "exact", json!({}));
    postgres["job"] = json!("postgres");
    tree.catalogue(
        "test",
        vec![
            figure("t.a", "test", "lower", "exact", json!({})),
            figure("t.b", "test", "lower", "exact", json!({})),
            postgres,
        ],
    );
    tree.catalogue(
        "runtime",
        vec![figure("r.a", "runtime", "lower", "exact", json!({}))],
    );
    tree.baseline(
        "test",
        vec![entry("t.a", 1), entry("t.b", 1), entry("t.p", 1)],
    );
    tree.baseline("runtime", vec![entry("r.a", 1)]);
    let head = tree.commit("lanes");
    tree.record("t.a", 1);
    // t.p is of job postgres and r.a of a lane not given: neither is missing.
    tree.check("test").fails(&[("missing", "t.b")]);
    tree.record("t.b", 1);
    tree.check("test").ok();

    // A measurement whose id no lane enum holds.
    tree.write_json(
        "target/kpi/measured/t.zz.json",
        &json!({ "id": "t.zz", "value": 1, "commit": head }),
    );
    tree.check("test").fails(&[("missing", "t.zz")]);
}

#[test]
fn a_baseline_worse_than_the_compared_revision_needs_authorized_by() {
    let tree = Tree::new("baseline-worse");
    tree.lane("test", &["t.lower", "t.higher"]);
    tree.catalogue(
        "test",
        vec![
            figure(
                "t.lower",
                "test",
                "lower",
                "exact",
                json!({ "absolute": 0 }),
            ),
            figure(
                "t.higher",
                "test",
                "higher",
                "exact",
                json!({ "absolute": 0 }),
            ),
        ],
    );
    let without = tree.commit("lane test, no baseline yet");
    tree.baseline("test", vec![entry("t.lower", 10), entry("t.higher", 10)]);
    let base = tree.commit("baseline");
    let against = |rev: &str| {
        tree.kpi(
            &["check", "--job", "gate", "--lane", "test", "--against", rev],
            &[],
        )
    };

    // A worse value, in the working tree beside the compared revision `base`.
    tree.baseline("test", vec![entry("t.lower", 12), entry("t.higher", 10)]);
    tree.record("t.lower", 12);
    tree.record("t.higher", 10);
    against(&base).fails(&[("baseline-worse-without-decision", "t.lower")]);
    let mut decided = entry("t.lower", 12);
    decided["authorized_by"] = json!("D-1");
    tree.baseline("test", vec![decided.clone(), entry("t.higher", 10)]);
    against(&base).ok();

    // A wider tolerance.
    tree.catalogue(
        "test",
        vec![
            figure(
                "t.lower",
                "test",
                "lower",
                "exact",
                json!({ "absolute": 0 }),
            ),
            figure(
                "t.higher",
                "test",
                "higher",
                "exact",
                json!({ "absolute": 2 }),
            ),
        ],
    );
    against(&base).fails(&[("baseline-worse-without-decision", "t.higher")]);
    let mut wider = entry("t.higher", 10);
    wider["authorized_by"] = json!("D-2");
    tree.baseline("test", vec![decided, wider]);
    against(&base).ok();

    // A revision without the lane's baseline file: passes with the printed line.
    tree.baseline("test", vec![entry("t.lower", 12), entry("t.higher", 10)]);
    against(&without)
        .ok()
        .says("kpi: lane test: no kpi/baseline/test.json on");
    against(&base).fails(&[
        ("baseline-worse-without-decision", "t.lower"),
        ("baseline-worse-without-decision", "t.higher"),
    ]);
}

#[test]
fn a_measurement_of_another_commit_is_stale() {
    let tree = two_directions("stale", json!({ "absolute": 0 }), 10);
    tree.record("t.lower", 1000);
    tree.record("t.higher", 10);
    tree.commit("next");
    // Recorded at the previous commit: stale, and the far worse value is not compared.
    let run = tree.check("test");
    run.fails(&[("stale", "t.lower"), ("stale", "t.higher")]);
    assert!(!run.stdout().contains("kpi: worse"), "{}", run.text());
    tree.record("t.lower", 10);
    tree.record("t.higher", 10);
    tree.check("test").ok();

    // With GITHUB_RUN_ID: one of another run is stale, one of the same is not.
    let check = |run: &str| {
        tree.kpi(
            &[
                "check",
                "--job",
                "gate",
                "--lane",
                "test",
                "--against",
                "none",
            ],
            &[("GITHUB_RUN_ID", run)],
        )
    };
    tree.kpi(&["record", "t.lower", "10"], &[("GITHUB_RUN_ID", "1")])
        .ok();
    tree.kpi(&["record", "t.higher", "10"], &[("GITHUB_RUN_ID", "1")])
        .ok();
    check("2").fails(&[("stale", "t.lower"), ("stale", "t.higher")]);
    check("1").ok();
}

#[test]
fn a_lane_that_does_not_match_its_enum_fails() {
    let tree = Tree::new("unmatched");
    tree.lane("test", &["v0", "v1", "v2", "v3"]);
    tree.catalogue(
        "test",
        vec![
            figure("v0", "test", "lower", "exact", json!({})),
            figure("v2", "test", "lower", "exact", json!({})),
            figure("v3", "runtime", "lower", "exact", json!({})),
            figure("c9", "test", "lower", "exact", json!({})),
        ],
    );
    tree.baseline(
        "test",
        vec![
            entry("v0", 1),
            entry("v1", 1),
            entry("v3", 1),
            entry("b9", 1),
        ],
    );
    tree.lane("runtime", &["r.a"]);
    tree.catalogue(
        "runtime",
        vec![figure("r.a", "runtime", "lower", "exact", json!({}))],
    );
    tree.baseline("runtime", vec![entry("r.a", 1)]);
    tree.lane("build", &["b.a"]);
    tree.catalogue(
        "build",
        vec![figure("b.a", "build", "lower", "exact", json!({}))],
    );
    tree.commit("lanes");
    tree.record("v0", 1);
    tree.record("r.a", 1);
    // v1: no catalogue entry; v2: no baseline entry; v3: a catalogue entry of another lane;
    // c9 and b9: ids the enum does not hold.
    tree.check("test").fails(&[
        ("unmatched", "v1"),
        ("unmatched", "v2"),
        ("unmatched", "v3"),
        ("unmatched", "c9"),
        ("unmatched", "b9"),
    ]);
    tree.check("runtime").ok();
    // No baseline file: not held, and b.a, never measured, is not missing.
    let run = tree.check("build");
    run.ok().says("kpi: lane build: not held");
    assert_eq!(run.violations(), vec![]);
}

#[test]
fn a_sampled_figure_off_ci_is_not_compared() {
    let tree = Tree::new("sampled-off-ci");
    tree.lane("test", &["s.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "s.a",
            "test",
            "lower",
            "sampled",
            json!({ "percent": 10 }),
        )],
    );
    tree.baseline("test", vec![entry("s.a", 100)]);
    tree.commit("sampled");
    tree.record("s.a", 500);
    tree.check("test")
        .ok()
        .says("kpi: lane test: s.a is sampled and is compared only on CI");
    tree.kpi(
        &[
            "check",
            "--job",
            "gate",
            "--lane",
            "test",
            "--against",
            "none",
        ],
        &[("GITHUB_ACTIONS", "true")],
    )
    .fails(&[("worse", "s.a")]);
}

#[test]
fn a_baseline_that_does_not_parse_or_holds_a_broken_spread_is_refused() {
    let tree = Tree::new("refused");
    tree.lane("test", &["s.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "s.a",
            "test",
            "lower",
            "sampled",
            json!({ "percent": 10 }),
        )],
    );
    tree.commit("lane");
    tree.baseline("test", vec![json!({ "id": "s.a", "value": "ten" })]);
    tree.check("test").refused().says("kpi/baseline/test.json");
    // A measurement of the figure, so the refusal below is the unknown field's, not the one of an
    // empty measurement directory (story:kpi-take-refuses-an-empty-measurement).
    tree.record("s.a", 10);
    tree.baseline(
        "test",
        vec![json!({ "id": "s.a", "value": 10, "extra": 1 })],
    );
    tree.check("test").refused().says("extra");
    let spread = |min: i64, median: i64, max: i64| {
        json!({ "id": "s.a", "value": median, "spread": {
            "runs": 3, "median": median, "min": min, "max": max, "first_run": "1", "last_run": "3" } })
    };
    tree.baseline("test", vec![spread(11, 10, 12)]);
    tree.check("test").refused().says("min <= median <= max");
    tree.baseline("test", vec![spread(9, 13, 12)]);
    tree.check("test").refused().says("min <= median <= max");
    tree.baseline("test", vec![spread(9, 10, 12)]);
    tree.record("s.a", 10);
    tree.check("test").ok();
}

/// The class of the adversary's round-1 cases: every way a baseline loosens against the compared
/// revision (a worse value, a wider tolerance, `better` flipped, an exact figure made sampled, the
/// baseline file deleted) fails without a decision of this change, and an `authorized_by` the
/// compared entry already carries is none; a new one lets each pass but the deletion.
#[test]
fn every_loosening_against_the_compared_revision_needs_a_decision_of_this_change() {
    let tree = Tree::new("loosening");
    tree.lane("test", &["t.a", "t.p"]);
    let mut postgres = figure("t.p", "test", "lower", "exact", json!({}));
    postgres["job"] = json!("postgres");
    let with = |better: &str, kind: &str, absolute: i64| {
        vec![
            figure("t.a", "test", better, kind, json!({ "absolute": absolute })),
            postgres.clone(),
        ]
    };
    let decided = |value: i64, decision: &str| {
        let mut e = entry("t.a", value);
        e["authorized_by"] = json!(decision);
        vec![e, entry("t.p", 1)]
    };
    tree.catalogue("test", with("lower", "exact", 0));
    tree.baseline("test", decided(10, "D-1"));
    let base = tree.commit("baseline, authorized by D-1");
    tree.record("t.a", 10);
    let against = || {
        tree.kpi(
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
        )
    };
    against().ok();

    // Each loosening, with the carried D-1, fails; with D-2, passes.
    let cases: [(&str, &str, i64, i64); 4] = [
        ("lower", "exact", 1, 10),
        ("higher", "exact", 0, 10),
        ("lower", "sampled", 0, 10),
        ("lower", "exact", 0, 11),
    ];
    for (better, kind, absolute, value) in cases {
        tree.catalogue("test", with(better, kind, absolute));
        tree.baseline("test", decided(value, "D-1"));
        tree.record("t.a", value);
        against()
            .fails(&[("baseline-worse-without-decision", "t.a")])
            .says("is the compared entry's");
        tree.baseline("test", decided(value, "D-2"));
        against().ok();
    }

    // The baseline file deleted: the figure of the job is named, the one of another job is not,
    // and no entry is left to authorize it.
    tree.catalogue("test", with("lower", "exact", 0));
    std::fs::remove_file(tree.path("kpi/baseline/test.json")).unwrap();
    against().fails(&[("baseline-worse-without-decision", "t.a")]);
    tree.kpi(
        &[
            "check",
            "--job",
            "postgres",
            "--lane",
            "test",
            "--against",
            &base,
        ],
        &[],
    )
    .fails(&[("baseline-worse-without-decision", "t.p")]);
}

/// A file of the workspace root, two levels above this crate.
fn workspace(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Lane `test` with the workspace's enum and this catalogue and baseline text, committed; the
/// other figures of job `gate` recorded at their baseline values and `test.workspace.step_ms` at
/// `step`; checked as on CI.
fn hold_the_step(name: &str, catalogue: &str, baseline: &str, step: i64) -> crate::support::Run {
    let schema = format!(
        "{}/spindle.kpi_test.Figure.schema.json",
        crate::support::SCHEMAS
    );
    let tree = Tree::new(name);
    tree.write(&schema, &workspace(&schema));
    tree.write("ess/kpi/test.json", catalogue);
    tree.write("kpi/baseline/test.json", baseline);
    tree.commit("lane test");
    let catalogue = tree.json("ess/kpi/test.json");
    let baseline = tree.json("kpi/baseline/test.json");
    for kpi in catalogue["figures"].as_array().unwrap() {
        if kpi["job"] != "gate" {
            continue;
        }
        let id = kpi["id"].as_str().unwrap();
        let value = if id == "test.workspace.step_ms" {
            step
        } else {
            baseline["figures"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id)
                .unwrap()["value"]
                .as_i64()
                .unwrap()
        };
        tree.record(id, value);
    }
    tree.kpi(
        &[
            "check",
            "--job",
            "gate",
            "--lane",
            "test",
            "--against",
            "none",
        ],
        &[("GITHUB_ACTIONS", "true")],
    )
}

/// story:kpi-sampled-band-holds-runner-spread: the Gate of pull request 146 (run 46405613602)
/// failed attempt 1 on 103033 against the band of 18336e24e (its two files copied into
/// `tests/samples/kpi-18336e24e/`); wave 53's rebanded files of 33363af34 (copied into
/// `tests/samples/kpi-33363af34/`) hold it, up to their edge 106819.
#[test]
fn the_rebanded_step_holds_the_slow_runner_that_failed_pull_request_146() {
    let old_catalogue = include_str!("../samples/kpi-18336e24e/ess-kpi-test.json");
    let old_baseline = include_str!("../samples/kpi-18336e24e/kpi-baseline-test.json");
    hold_the_step("step-18336e24e", old_catalogue, old_baseline, 103_033)
        .fails(&[("worse", "test.workspace.step_ms")])
        .says("kpi: worse test.workspace.step_ms: 103033 against the baseline 76299, lower is better, band 20601");

    let catalogue = include_str!("../samples/kpi-33363af34/ess-kpi-test.json");
    let baseline = include_str!("../samples/kpi-33363af34/kpi-baseline-test.json");
    hold_the_step("step-33363af34", catalogue, baseline, 103_033).ok();
    hold_the_step("step-33363af34-edge", catalogue, baseline, 106_819).ok();
    hold_the_step("step-33363af34-over", catalogue, baseline, 106_820)
        .fails(&[("worse", "test.workspace.step_ms")])
        .says("106820 against the baseline 76299, lower is better, band 30520");
}

/// story:test-step-headroom: the workspace's files, seeded from wave 54's 20 Gate attempts
/// (baseline 65200, band 51 %), hold the step up to their edge 98452 and fail it at 98453.
#[test]
fn the_seeded_step_holds_up_to_its_edge() {
    let catalogue = workspace("ess/kpi/test.json");
    let baseline = workspace("kpi/baseline/test.json");
    hold_the_step("step-edge", &catalogue, &baseline, 98_452).ok();
    hold_the_step("step-over", &catalogue, &baseline, 98_453)
        .fails(&[("worse", "test.workspace.step_ms")])
        .says("kpi: worse test.workspace.step_ms: 98453 against the baseline 65200, lower is better, band 33252");
}
