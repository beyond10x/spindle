//! Adversary round 1 of wave 54, `story:kpi-take-refuses-an-empty-measurement`: the order of the
//! refusal against a baseline that does not parse, the guard `check.rs:425` that the refusal makes
//! pass on its own, the boundaries of the measurement directory, and the workflows' call shapes on
//! the committed catalogues and baselines.

use serde_json::json;

use crate::support::{Tree, entry, figure};

const DOWNLOADED: &str = "target/downloaded";

/// Lane `test` with the exact `t.a` of job `gate`, committed without a baseline.
fn lane_test(name: &str) -> Tree {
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
    tree.commit("lane test");
    tree
}

fn empty(tree: &Tree, dir: &str) {
    let _ = std::fs::remove_dir_all(tree.path(dir));
    std::fs::create_dir_all(tree.path(dir)).unwrap();
}

/// The story's Outcome and the `spindle-kpi` row of AGENTS.md: "The refusal is decided after every
/// document has been read. A baseline that does not parse keeps its own refusal." `check` holds it
/// (`check.rs:420`); `take` decides the refusal before it reads a baseline, so the baseline's own
/// refusal is replaced by the empty directory's.
#[test]
fn adv_w54_u2_take_on_an_empty_directory_keeps_the_refusal_of_a_baseline_that_does_not_parse() {
    let tree = lane_test("adv54-take-broken-baseline");
    tree.baseline("test", vec![json!({ "id": "t.a", "value": "ten" })]);
    empty(&tree, DOWNLOADED);
    // check: the baseline's refusal, not the directory's.
    tree.kpi(
        &[
            "check",
            "--job",
            "gate",
            "--lane",
            "test",
            "--against",
            "none",
            "--measured",
            DOWNLOADED,
        ],
        &[],
    )
    .refused()
    .says("kpi/baseline/test.json");
    // take: the same document, the same order.
    tree.kpi(&["take", "--lane", "test", "--measured", DOWNLOADED], &[])
        .refused()
        .says("kpi/baseline/test.json");
}

/// `check.rs:425` asserts only `.refused()` for a baseline entry with an unknown field, on an empty
/// directory. Since this story the same call on a baseline that parses is refused too, so that line
/// passes whether or not the unknown field is refused. The assertion it means: with a measurement
/// of the figure, the unknown field alone refuses, and names the field.
#[test]
fn adv_w54_u2_an_unknown_baseline_field_is_refused_for_the_field_not_for_the_empty_directory() {
    let tree = Tree::new("adv54-unknown-field");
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
    // The shape of check.rs:425 without its defect: a baseline that parses, on an empty directory.
    tree.baseline("test", vec![entry("s.a", 10)]);
    let vacuous = tree.check("test");
    assert_eq!(
        vacuous.code(),
        2,
        "check.rs:425's assertion no longer holds on a valid baseline:\n{}",
        vacuous.text()
    );
    // The assertion check.rs:425 means.
    tree.record("s.a", 10);
    tree.check("test").ok();
    tree.baseline(
        "test",
        vec![json!({ "id": "s.a", "value": 10, "extra": 1 })],
    );
    tree.check("test").refused().says("extra");
}

/// What a measurement directory may hold or be, other than measurements of the call's figures.
#[test]
fn adv_w54_u2_the_directory_boundaries_refuse_or_read_as_named() {
    let tree = lane_test("adv54-boundaries");
    tree.baseline("test", vec![entry("t.a", 5)]);
    tree.commit("baseline");
    let head = tree.git(&["rev-parse", "HEAD"]);
    let take = |dir: &str| tree.kpi(&["take", "--lane", "test", "--measured", dir], &[]);

    // Only files that are not measurements: another extension and a hidden measurement.
    empty(&tree, DOWNLOADED);
    tree.write(&format!("{DOWNLOADED}/README.txt"), "not a measurement\n");
    tree.write_json(
        &format!("{DOWNLOADED}/.t.a.json"),
        &json!({ "id": "t.a", "value": 3, "commit": head }),
    );
    take(DOWNLOADED)
        .refused()
        .says(DOWNLOADED)
        .says("holds no measurement");

    // A directory reached through a symbolic link is read.
    tree.write_json(
        "kpi-measured/t.a.json",
        &json!({ "id": "t.a", "value": 5, "commit": head }),
    );
    std::os::unix::fs::symlink(tree.path("kpi-measured"), tree.path("linked")).unwrap();
    take("linked")
        .ok()
        .says("kpi: take: linked: 1 figures of lanes test measured, 0 taken into the baseline");

    // A dangling link is a directory that does not exist.
    std::os::unix::fs::symlink(tree.path("gone"), tree.path("dangling")).unwrap();
    take("dangling")
        .refused()
        .says("dangling")
        .says("does not exist");

    // A regular file named as the directory is refused, not read as empty.
    tree.write("kpi-measured.zip", "PK\n");
    take("kpi-measured.zip").refused().says("kpi-measured.zip");

    // A JSON file that is no measurement is refused by its own name.
    empty(&tree, DOWNLOADED);
    tree.write(&format!("{DOWNLOADED}/t.a.json"), "{\"id\": 1}\n");
    take(DOWNLOADED)
        .refused()
        .says("no spindle.kpi.Measurement");

    assert_eq!(
        tree.json("kpi/baseline/test.json")["figures"][0]["value"],
        json!(5)
    );
}

/// A file of the workspace root, two levels above this crate.
fn workspace(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The workflows' and the Taskfile's call shapes on the committed lane enums, catalogues and
/// baselines (not stubs), each with only the figures its job records before the call: none is
/// refused.
#[test]
fn adv_w54_u2_the_ci_call_shapes_on_the_committed_lanes_are_not_refused() {
    let tree = Tree::new("adv54-committed-lanes");
    for lane in ["artefact", "build", "ci", "docs", "runtime", "test"] {
        let schema =
            format!("ess/generated/jsonschema/schema/types/spindle.kpi_{lane}.Figure.schema.json");
        tree.write(&schema, &workspace(&schema));
        let catalogue = format!("ess/kpi/{lane}.json");
        tree.write(&catalogue, &workspace(&catalogue));
        let baseline = format!("kpi/baseline/{lane}.json");
        tree.write(&baseline, &workspace(&baseline));
    }
    tree.commit("committed lanes");
    let ci = [("GITHUB_ACTIONS", "true"), ("GITHUB_RUN_ID", "7")];
    let releases = [
        "artefact.release.x86_64-unknown-linux-gnu.published_binary_bytes",
        "artefact.release.aarch64-unknown-linux-gnu.published_binary_bytes",
        "artefact.release.x86_64-unknown-linux-musl.published_binary_bytes",
        "artefact.release.aarch64-apple-darwin.published_binary_bytes",
        "artefact.release.x86_64-apple-darwin.published_binary_bytes",
        "artefact.release.ui.dist_bytes",
        "artefact.release.ui.panel_bytes",
    ];
    let images = [
        "artefact.release.image.linux-amd64.bytes",
        "artefact.release.image.linux-arm64.bytes",
    ];
    // (what records before the call, job, lanes)
    let shapes: Vec<(Vec<&str>, &str, &str)> = vec![
        (vec!["ci.gate.wall_ms"], "gate", "ci"),
        (vec!["ci.macos.wall_ms"], "macos", "ci"),
        (vec!["docs.page_check_ms", "docs.build_ms"], "docs", "docs"),
        (
            vec!["docs.page_check_ms", "docs.build_ms", "ci.docs.wall_ms"],
            "docs",
            "ci",
        ),
        (releases.to_vec(), "release", "artefact"),
        (
            releases.iter().chain(images.iter()).copied().collect(),
            "release-image",
            "artefact",
        ),
        (vec!["test.postgres.run_ms"], "postgres", "test"),
        (vec!["test.workspace.tests"], "gate", "runtime,test,build"),
    ];
    for (ids, job, lanes) in shapes {
        let _ = std::fs::remove_dir_all(tree.path("target/kpi/measured"));
        for id in &ids {
            let run = tree.kpi(&["record", id, "1"], &ci);
            assert_eq!(run.code(), 0, "record {id}:\n{}", run.text());
        }
        let run = tree.kpi(
            &["check", "--job", job, "--lane", lanes, "--against", "none"],
            &ci,
        );
        assert_ne!(
            run.code(),
            2,
            "check --job {job} --lane {lanes} on {ids:?} was refused:\n{}",
            run.text()
        );
    }
}
