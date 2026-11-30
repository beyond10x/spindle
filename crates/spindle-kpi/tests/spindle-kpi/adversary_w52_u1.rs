//! The adversary's cases of `story:kpi-build-figures` (wave 52, unit U1): `measure lock` on the
//! sources a real `Cargo.lock` holds (registry, git, none) and on the lock formats 1, 3 and 4; one
//! version of a name from two sources held twice; an empty lock refused; a lock that gains a
//! second version failing `check` as worse; and the order of the build line and the line that
//! records its time in `check:the_tests_pass_within_the_budget`.

use std::fs;
use std::path::PathBuf;

use serde_json::json;

use crate::support::{Tree, entry, figure};

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";
const GIT: &str =
    "git+https://example.invalid/foo?rev=abc#0123456789abcdef0123456789abcdef01234567";

fn tree(name: &str) -> Tree {
    let tree = Tree::new(name);
    tree.lane("build", &["b.packages", "b.duplicates"]);
    tree.commit("lane");
    tree
}

fn lock_args(file: &str) -> [&str; 7] {
    [
        "measure",
        "lock",
        file,
        "--packages",
        "b.packages",
        "--duplicates",
        "b.duplicates",
    ]
}

fn value(tree: &Tree, id: &str) -> Option<i64> {
    let path = format!("target/kpi/measured/{id}.json");
    tree.path(&path)
        .exists()
        .then(|| tree.json(&path)["value"].as_i64())
        .flatten()
}

/// Five entries: `foo 1.0.0` from crates.io and the same version from git, a workspace member and
/// a path dependency without a source, and `bar` once. `header` is the lock's first lines.
fn five_entries(header: &str) -> String {
    format!(
        "{header}\
[[package]]\nname = \"foo\"\nversion = \"1.0.0\"\nsource = \"{REGISTRY}\"\n\n\
[[package]]\nname = \"foo\"\nversion = \"1.0.0\"\nsource = \"{GIT}\"\n\n\
[[package]]\nname = \"member\"\nversion = \"0.1.0\"\ndependencies = [\n \"foo 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)\",\n \"local\",\n]\n\n\
[[package]]\nname = \"local\"\nversion = \"0.1.0\"\n\n\
[[package]]\nname = \"bar\"\nversion = \"2.0.0\"\nsource = \"{REGISTRY}\"\n"
    )
}

/// lock.rs:19-20 says one version from two sources is held more than once; the unit's sample has
/// no such entry, so a key without the source (refusing it as "listed twice") or a count of
/// distinct versions (holding it once) passes the unit's cases.
#[test]
fn one_version_from_a_registry_and_from_git_is_held_twice() {
    let tree = tree("adv-w52-lock-two-sources");
    tree.write("Cargo.lock", &five_entries("version = 4\n\n"));
    tree.kpi(&lock_args("Cargo.lock"), &[])
        .ok()
        .says("5 packages, 1 names listed more than once (another version or another source): foo");
    assert_eq!(value(&tree, "b.packages"), Some(5));
    assert_eq!(value(&tree, "b.duplicates"), Some(1));
}

/// The formats Cargo has written: 4 and 3 name their version, 1 has none and a `[metadata]`
/// table of checksums. Each counts the same five entries.
#[test]
fn lock_formats_1_3_and_4_count_alike() {
    let tree = tree("adv-w52-lock-formats");
    let v1 = format!(
        "{}\n[metadata]\n\"checksum foo 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)\" = \"00\"\n",
        five_entries("")
    );
    for (file, text) in [
        ("v4.lock", five_entries("version = 4\n\n")),
        ("v3.lock", five_entries("version = 3\n\n")),
        ("v1.lock", v1),
    ] {
        tree.write(file, &text);
        tree.kpi(&lock_args(file), &[]).ok().says(
            "5 packages, 1 names listed more than once (another version or another source): foo",
        );
        assert_eq!(value(&tree, "b.packages"), Some(5), "{file}");
        assert_eq!(value(&tree, "b.duplicates"), Some(1), "{file}");
    }
}

/// An empty file is TOML with no entry: refused, nothing recorded.
#[test]
fn an_empty_lock_is_refused_and_records_nothing() {
    let tree = tree("adv-w52-lock-empty");
    tree.write("empty.lock", "");
    tree.kpi(&lock_args("empty.lock"), &[])
        .refused()
        .says("no [[package]]");
    assert_eq!(value(&tree, "b.packages"), None);
    assert_eq!(value(&tree, "b.duplicates"), None);
}

/// The acceptance's scratch change, as a case: a lock that gains a second version of a name (and
/// so a package) fails `check` as worse on both exact figures; the same lock passes against its
/// own counts.
#[test]
fn a_lock_that_gains_a_second_version_fails_check_as_worse() {
    let tree = Tree::new("adv-w52-lock-worse");
    tree.lane("build", &["b.packages", "b.duplicates"]);
    tree.catalogue(
        "build",
        vec![
            figure(
                "b.packages",
                "build",
                "lower",
                "exact",
                json!({ "absolute": 0 }),
            ),
            figure(
                "b.duplicates",
                "build",
                "lower",
                "exact",
                json!({ "absolute": 0 }),
            ),
        ],
    );
    tree.baseline(
        "build",
        vec![entry("b.packages", 4), entry("b.duplicates", 0)],
    );
    let one = "version = 4\n\n[[package]]\nname = \"syn\"\nversion = \"1.0.109\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"b\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"c\"\nversion = \"0.1.0\"\n";
    tree.write("Cargo.lock", one);
    tree.commit("baseline");
    tree.kpi(&lock_args("Cargo.lock"), &[]).ok();
    tree.check("build").ok();

    let two = format!(
        "{one}\n[[package]]\nname = \"syn\"\nversion = \"2.0.87\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
    );
    tree.write("Cargo.lock", &two);
    tree.commit("a second syn");
    tree.kpi(&lock_args("Cargo.lock"), &[])
        .ok()
        .says("5 packages, 1 names listed more than once (another version or another source): syn");
    tree.check("build")
        .fails(&[("worse", "b.packages"), ("worse", "b.duplicates")]);
}

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .unwrap()
        .to_path_buf()
}

/// The `- ` commands of the task `name` of a Taskfile, in order.
fn task_commands(taskfile: &str, name: &str) -> Vec<String> {
    let head = format!("  {name}:");
    let mut on = false;
    let mut commands = Vec::new();
    for line in taskfile.lines() {
        if line == head {
            on = true;
            continue;
        }
        if on && line.starts_with("  ") && !line.starts_with("   ") && !line.trim().is_empty() {
            break;
        }
        if on && line.starts_with("      - ") {
            commands.push(line["      - ".len()..].to_owned());
        }
    }
    commands
}

/// Why the build time of a Taskfile's test step can be stale: the line that records it must come
/// right after the `--no-run` line, which clears the file before it times the build into it. A
/// record placed before the build reads the time an earlier run left in
/// `target/kpi/within/build.gate.test_build_ms`.
fn build_record_faults(taskfile: &str) -> Vec<String> {
    let file = "target/kpi/within/build.gate.test_build_ms";
    let commands = task_commands(taskfile, "check:the_tests_pass_within_the_budget");
    let build = commands.iter().position(|c| c.contains("--no-run"));
    let record = commands.iter().position(|c| {
        c.contains(&format!(
            "record build.gate.test_build_ms --from-file {file}"
        ))
    });
    let mut faults = Vec::new();
    match (build, record) {
        (Some(b), Some(r)) => {
            if r != b + 1 {
                faults.push(format!("the record is command {r}, the build {b}"));
            }
            if !commands[b].starts_with(&format!("rm -f {file} && WITHIN_RECORD={file} ")) {
                faults.push(format!(
                    "the build does not clear and time into {file}: {}",
                    commands[b]
                ));
            }
        }
        _ => faults.push(format!("no build or no record line: {commands:?}")),
    }
    faults
}

/// The guard of `check:within_fails_over_its_bound` (Taskfile.yml:102-104) greps for the record
/// line anywhere in the step, so a copy that records before it builds passes it; this case holds
/// the order on the tree and refuses that copy and one whose build does not clear the file.
#[test]
fn the_build_time_is_recorded_right_after_the_build_that_writes_it() {
    let taskfile = fs::read_to_string(workspace().join("Taskfile.yml")).unwrap();
    assert_eq!(build_record_faults(&taskfile), Vec::<String>::new());

    let commands = task_commands(&taskfile, "check:the_tests_pass_within_the_budget");
    let build = commands.iter().find(|c| c.contains("--no-run")).unwrap();
    let record = commands
        .iter()
        .find(|c| c.contains("record build.gate.test_build_ms"))
        .unwrap();
    let swapped = taskfile.replacen(
        &format!("      - {build}\n      - {record}\n"),
        &format!("      - {record}\n      - {build}\n"),
        1,
    );
    assert_ne!(swapped, taskfile, "the swap changed nothing");
    assert_ne!(build_record_faults(&swapped), Vec::<String>::new());

    let unclear = taskfile.replacen(
        "rm -f target/kpi/within/build.gate.test_build_ms && ",
        "",
        1,
    );
    assert_ne!(unclear, taskfile, "the cut changed nothing");
    assert_ne!(build_record_faults(&unclear), Vec::<String>::new());
}
