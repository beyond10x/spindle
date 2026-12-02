//! `check --not-held <id>`: a figure the caller did not measure on purpose (the Gate's test build on
//! a Rust cache miss, `scripts/kpi-cache-hit.sh`) is neither missing nor compared, and the check
//! says so; every other figure is held as before. An id no lane enum holds is refused.

use serde_json::json;

use crate::support::{Run, Tree, entry, figure};

const CI: [(&str, &str); 1] = [("GITHUB_ACTIONS", "true")];

/// Lane `build` with a sampled `b.test_build_ms` and an exact `b.packages` of job `gate`, each at
/// 100 with a band of 10 %, committed; `b.packages` recorded at 100.
fn lane_build(name: &str) -> Tree {
    let tree = Tree::new(name);
    tree.lane("build", &["b.test_build_ms", "b.packages"]);
    tree.catalogue(
        "build",
        vec![
            figure(
                "b.test_build_ms",
                "build",
                "lower",
                "sampled",
                json!({ "percent": 10 }),
            ),
            figure(
                "b.packages",
                "build",
                "lower",
                "exact",
                json!({ "percent": 10 }),
            ),
        ],
    );
    tree.baseline(
        "build",
        vec![entry("b.test_build_ms", 100), entry("b.packages", 100)],
    );
    tree.commit("lane build");
    tree.record("b.packages", 100);
    tree
}

fn check(tree: &Tree, extra: &[&str]) -> Run {
    let mut args = vec![
        "check",
        "--job",
        "gate",
        "--lane",
        "build",
        "--against",
        "none",
    ];
    args.extend_from_slice(extra);
    tree.kpi(&args, &CI)
}

#[test]
fn a_figure_not_measured_is_missing_unless_it_is_not_held() {
    let tree = lane_build("not-held-missing");
    check(&tree, &[]).fails(&[("missing", "b.test_build_ms")]);

    let run = check(&tree, &["--not-held", "b.test_build_ms"]);
    run.ok()
        .says("kpi: lane build: b.test_build_ms: not held (--not-held)")
        .says("1 figures compared");
    assert_eq!(run.violations(), vec![]);
}

#[test]
fn a_figure_not_held_is_not_compared_and_the_others_are() {
    let tree = lane_build("not-held-compared");
    tree.record("b.test_build_ms", 1000);
    check(&tree, &[]).fails(&[("worse", "b.test_build_ms")]);
    check(&tree, &["--not-held", "b.test_build_ms"]).ok();

    tree.record("b.packages", 1000);
    check(&tree, &["--not-held", "b.test_build_ms"]).fails(&[("worse", "b.packages")]);
}

#[test]
fn a_not_held_id_no_lane_enum_holds_is_refused() {
    let tree = lane_build("not-held-unknown");
    check(&tree, &["--not-held", "b.test_build"])
        .refused()
        .says("b.test_build");
}
