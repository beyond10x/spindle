//! `story:kpi-take-refuses-an-empty-measurement`: `take` and `check` refuse (exit 2) a measurement
//! directory that does not exist or holds no measurement of a figure the call is about, name the
//! directory, the lanes and the job, and say where a downloaded directory sits; `take` closes with
//! a line naming what it read. A lane the call does not hold refuses nothing.

use serde_json::{Value, json};

use crate::support::{Run, Tree, entry, figure};

const DOWNLOADED: &str = "target/downloaded";
const CI: [(&str, &str); 1] = [("GITHUB_ACTIONS", "true")];

/// A catalogue entry of `job`.
fn of_job(id: &str, lane: &str, job: &str, kind: &str) -> Value {
    let mut kpi = figure(id, lane, "lower", kind, json!({ "percent": 10 }));
    kpi["job"] = json!(job);
    kpi
}

/// A measurement of `id` at `value` and the commit `HEAD`, written into `dir` as a downloaded run
/// artifact holds it.
fn measured(tree: &Tree, dir: &str, id: &str, value: i64) {
    let head = tree.git(&["rev-parse", "HEAD"]);
    tree.write_json(
        &format!("{dir}/{id}.json"),
        &json!({ "id": id, "value": value, "commit": head }),
    );
}

/// An empty directory `dir`.
fn empty(tree: &Tree, dir: &str) {
    let _ = std::fs::remove_dir_all(tree.path(dir));
    std::fs::create_dir_all(tree.path(dir)).unwrap();
}

fn take(tree: &Tree, extra: &[&str]) -> Run {
    let mut args = vec!["take", "--lane", "test", "--measured", DOWNLOADED];
    args.extend_from_slice(extra);
    tree.kpi(&args, &[])
}

fn check(tree: &Tree, job: &str, lane: &str, against: &str, env: &[(&str, &str)]) -> Run {
    tree.kpi(
        &[
            "check",
            "--job",
            job,
            "--lane",
            lane,
            "--against",
            against,
            "--measured",
            DOWNLOADED,
        ],
        env,
    )
}

/// Lane `test` with the exact `t.a` of job `gate` in its catalogue, a baseline of `t.a` at `value`
/// when given, and lane `runtime` with `r.a`; committed.
fn lane_test(name: &str, value: Option<i64>) -> Tree {
    let tree = Tree::new(name);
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
    if let Some(value) = value {
        tree.baseline("test", vec![entry("t.a", value)]);
    }
    tree.lane("runtime", &["r.a"]);
    tree.catalogue(
        "runtime",
        vec![figure(
            "r.a",
            "runtime",
            "lower",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    tree.commit("lanes");
    tree
}

fn no_missing(run: &Run) {
    assert!(!run.stdout().contains("kpi: missing"), "{}", run.text());
}

#[test]
fn take_refuses_a_directory_that_does_not_exist() {
    let tree = lane_test("empty-take-absent", None);
    take(&tree, &[])
        .refused()
        .says(DOWNLOADED)
        .says("does not exist")
        .says("test")
        .says("build node");
    assert!(!tree.path("kpi/baseline/test.json").exists());
}

#[test]
fn take_refuses_a_directory_without_a_figure_of_its_lanes() {
    let tree = lane_test("empty-take-none", Some(5));
    let before = tree.read("kpi/baseline/test.json");

    empty(&tree, DOWNLOADED);
    take(&tree, &[]).refused().says(DOWNLOADED).says("test");
    assert_eq!(tree.read("kpi/baseline/test.json"), before);

    measured(&tree, DOWNLOADED, "r.a", 1);
    take(&tree, &[]).refused().says(DOWNLOADED).says("test");
    assert_eq!(tree.read("kpi/baseline/test.json"), before);

    empty(&tree, DOWNLOADED);
    measured(&tree, DOWNLOADED, "t.a", 3);
    take(&tree, &["--job", "postgres"])
        .refused()
        .says(DOWNLOADED)
        .says("test")
        .says("postgres");
    assert_eq!(tree.read("kpi/baseline/test.json"), before);
}

#[test]
fn take_names_its_directory_when_nothing_changes() {
    let tree = lane_test("empty-take-equal", Some(5));
    let before = tree.read("kpi/baseline/test.json");
    measured(&tree, DOWNLOADED, "t.a", 5);
    take(&tree, &[]).ok().says(
        "kpi: take: target/downloaded: 1 figures of lanes test measured, 0 taken into the baseline",
    );
    assert_eq!(tree.read("kpi/baseline/test.json"), before);
}

#[test]
fn check_refuses_a_directory_that_does_not_exist() {
    let tree = lane_test("empty-check-absent", Some(5));
    let run = check(&tree, "gate", "test", "none", &[]);
    run.refused().says(DOWNLOADED).says("does not exist");
    no_missing(&run);

    let tree = Tree::new("empty-check-absent-sampled");
    tree.lane("test", &["s.a"]);
    tree.catalogue("test", vec![of_job("s.a", "test", "gate", "sampled")]);
    tree.baseline("test", vec![entry("s.a", 100)]);
    tree.commit("sampled");
    let run = check(&tree, "gate", "test", "none", &[]);
    run.refused().says(DOWNLOADED).says("does not exist");
    assert!(
        !run.stdout().contains("compared only on CI"),
        "{}",
        run.text()
    );
}

#[test]
fn check_refuses_a_directory_without_a_figure_of_its_job() {
    let tree = Tree::new("empty-check-job");
    tree.lane("ci", &["c.gate", "c.docs"]);
    tree.catalogue(
        "ci",
        vec![
            of_job("c.gate", "ci", "gate", "sampled"),
            of_job("c.docs", "ci", "docs", "sampled"),
        ],
    );
    tree.baseline("ci", vec![entry("c.gate", 100), entry("c.docs", 100)]);
    tree.commit("lane ci");
    measured(&tree, DOWNLOADED, "c.docs", 100);

    let run = check(&tree, "gate", "ci", "none", &CI);
    run.refused()
        .says(DOWNLOADED)
        .says("job gate")
        .says("lanes ci");
    no_missing(&run);
    check(&tree, "docs", "ci", "none", &CI).ok();
}

/// The lanes and jobs of the workflows' calls: lane `ci` with a wall time of `gate`, `macos` and
/// `docs`, lane `docs` with two `docs` figures, lane `artefact` with a `release` and a
/// `release-image` figure; each value equal to its baseline.
#[test]
fn the_ci_call_shapes_hold_one_figure_of_their_job() {
    let tree = Tree::new("empty-ci-shapes");
    tree.lane("ci", &["c.gate", "c.macos", "c.docs"]);
    tree.catalogue(
        "ci",
        vec![
            of_job("c.gate", "ci", "gate", "sampled"),
            of_job("c.macos", "ci", "macos", "sampled"),
            of_job("c.docs", "ci", "docs", "sampled"),
        ],
    );
    tree.baseline(
        "ci",
        vec![
            entry("c.gate", 100),
            entry("c.macos", 100),
            entry("c.docs", 100),
        ],
    );
    tree.lane("docs", &["d.a", "d.b"]);
    tree.catalogue(
        "docs",
        vec![
            of_job("d.a", "docs", "docs", "exact"),
            of_job("d.b", "docs", "docs", "exact"),
        ],
    );
    tree.baseline("docs", vec![entry("d.a", 100), entry("d.b", 100)]);
    tree.lane("artefact", &["a.release", "a.image"]);
    tree.catalogue(
        "artefact",
        vec![
            of_job("a.release", "artefact", "release", "exact"),
            of_job("a.image", "artefact", "release-image", "exact"),
        ],
    );
    tree.baseline(
        "artefact",
        vec![entry("a.release", 100), entry("a.image", 100)],
    );
    tree.commit("the base");
    tree.commit("the change");

    // As the workflows call it: the default directory, against HEAD^1, on CI.
    const MEASURED: &str = "target/kpi/measured";
    let call = |job: &str, lane: &str| {
        tree.kpi(
            &["check", "--job", job, "--lane", lane, "--against", "HEAD^1"],
            &CI,
        )
    };
    empty(&tree, MEASURED);
    measured(&tree, MEASURED, "c.macos", 100);
    call("macos", "ci").ok();

    empty(&tree, MEASURED);
    for id in ["d.a", "d.b", "c.docs"] {
        measured(&tree, MEASURED, id, 100);
    }
    call("docs", "docs").ok();
    call("docs", "ci").ok();

    empty(&tree, MEASURED);
    measured(&tree, MEASURED, "a.release", 100);
    call("release", "artefact").ok();
    // release.yml runs it only when the image job ran, which records the image's size.
    let run = call("release-image", "artefact");
    run.refused().says(MEASURED).says("job release-image");
    no_missing(&run);
}

#[test]
fn check_passes_a_lane_it_does_not_hold() {
    let tree = lane_test("empty-not-held", Some(5));
    tree.lane("build", &["b.a"]);
    tree.catalogue(
        "build",
        vec![figure("b.a", "build", "lower", "exact", json!({}))],
    );
    let base = tree.commit("lane build without a baseline");
    empty(&tree, DOWNLOADED);
    check(&tree, "gate", "build", "none", &[])
        .ok()
        .says("kpi: lane build: not held");
    check(&tree, "macos", "test", "none", &[]).ok();

    // A baseline file deleted since the compared revision is not held either, and is a baseline
    // made worse, not a refusal.
    std::fs::remove_file(tree.path("kpi/baseline/test.json")).unwrap();
    check(&tree, "gate", "test", &base, &[]).fails(&[("baseline-worse-without-decision", "t.a")]);
}

#[test]
fn the_help_says_where_a_downloaded_directory_sits() {
    let tree = Tree::new("empty-help");
    for command in ["take", "check"] {
        tree.kpi(&[command, "--help"], &[])
            .ok()
            .says("outside target/")
            .says(".gitignore");
    }
}
