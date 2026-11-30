//! The conformance product of `ess/` made once per test run (`story:test-step-headroom`, D3):
//! the suite `synthesize` writes, its refusals and the suite `ess conform synthesize` writes,
//! published under `target/` behind one file lock and keyed by the digest of the specification's
//! files, the ESS pin and the sources that synthesise it ([`crate::suite_fixture`]).
//!
//! The case re-runs this test binary eight times at once, each child calling the fixture on a
//! copy of `ess/` with a store of the case's own (without `ess conform synthesize`, whose suite
//! of `ess/` the run's own fixture holds), so each opens the lock file as a file
//! description of its own, as the processes of a nextest run do.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::{once_per_run, suite_fixture};

/// The variables a child reads: the specification, the store and the file it writes its suite to.
const CHILD_SPEC: &str = "SPINDLE_TEST_FIXTURE_SPEC";
const CHILD_STORE: &str = "SPINDLE_TEST_FIXTURE_STORE";
const CHILD_OUT: &str = "SPINDLE_TEST_FIXTURE_OUT";
/// How many children call the fixture at once.
const CHILDREN: usize = 8;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A directory of this case's own under the test target directory, empty.
fn scratch() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("fixture")
        .join(format!("case-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// Copies the directory `from` to `to`.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("creating a directory");
    for entry in std::fs::read_dir(from).expect("reading a directory") {
        let entry = entry.expect("a directory entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a file type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copying a file");
        }
    }
}

/// Not a case of its own: the child [`the_suite_fixture_is_built_once_under_concurrency`] runs.
/// Without the child's variables it does nothing.
#[test]
fn a_child_reads_the_fixture() {
    let (Some(spec), Some(store), Some(out)) = (
        std::env::var_os(CHILD_SPEC),
        std::env::var_os(CHILD_STORE),
        std::env::var_os(CHILD_OUT),
    ) else {
        return;
    };
    let read = suite_fixture::library_of(Path::new(&spec), Path::new(&store));
    std::fs::write(out, read.suite).expect("the child writes the suite it read");
}

/// `n` children, each calling the fixture of `spec` in `store` and writing what it read to
/// `out/<i>.json`, started at once.
fn children(spec: &Path, store: &Path, out: &Path, n: usize) -> Vec<Child> {
    (0..n)
        .map(|index| {
            Command::new(std::env::current_exe().expect("this test binary"))
                .args([
                    "--exact",
                    "fixture::a_child_reads_the_fixture",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(CHILD_SPEC, spec)
                .env(CHILD_STORE, store)
                .env(CHILD_OUT, out.join(format!("{index}.json")))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .expect("a child starts")
        })
        .collect()
}

/// Waits for every child; each must pass.
fn passed(children: Vec<Child>) {
    for child in children {
        let output = child.wait_with_output().expect("the child ends");
        assert!(
            output.status.success(),
            "a child failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// The lines of the store's build counter: one per build.
fn builds(store: &Path) -> Vec<String> {
    std::fs::read_to_string(store.join(once_per_run::BUILDS))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_suite_fixture_is_built_once_under_concurrency() {
    let dir = scratch();
    let spec = dir.join("ess");
    copy(&root().join("ess"), &spec);
    let store = dir.join("store");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).expect("the children's directory");

    passed(children(&spec, &store, &out, CHILDREN));
    let built = builds(&store);
    assert_eq!(
        built.len(),
        1,
        "{CHILDREN} processes at once build the fixture once: {built:?}"
    );
    let read = (0..CHILDREN)
        .map(|index| std::fs::read(out.join(format!("{index}.json"))).expect("a child's suite"))
        .collect::<Vec<_>>();
    assert!(
        read.iter().all(|suite| *suite == read[0]),
        "every child read the same suite"
    );
    let key = suite_fixture::key_of(&spec);
    let published = suite_fixture::library_of(&spec, &store);
    assert_eq!(published.key, key);
    assert_eq!(published.suite.as_bytes(), read[0].as_slice());
    assert_eq!(
        builds(&store).len(),
        1,
        "a published copy is read, not built"
    );
    // The copy is `ess/` byte for byte, so its suite is the one `ess conform synthesize` writes
    // for `ess/`, which the run's fixture of `ess/` holds; the copy is built without `ess`.
    if let Some(written) = &suite_fixture::ess().ess_suite {
        assert_eq!(
            published.suite.trim_end(),
            written.trim_end(),
            "the published suite is the one `ess conform synthesize` writes"
        );
    }

    // One byte changed in the copy: the key moves and the fixture is built once more.
    let manifest = spec.join("ess-inputs.yaml");
    let mut text = std::fs::read_to_string(&manifest).expect("the manifest");
    text.push('\n');
    std::fs::write(&manifest, text).expect("the manifest is changed");
    let moved = suite_fixture::key_of(&spec);
    assert_ne!(moved, key, "a changed byte moves the key");
    passed(children(&spec, &store, &out, 2));
    let built = builds(&store);
    assert_eq!(built.len(), 2, "the changed copy is built once: {built:?}");
    let published = suite_fixture::library_of(&spec, &store);
    assert_eq!(
        published.key, moved,
        "the published copy carries the new key"
    );
    assert_eq!(
        std::fs::read_to_string(published.dir.join(once_per_run::KEY)).expect("its key file"),
        moved
    );
    assert!(
        !store.join(&key).exists(),
        "the copy under the old key is gone"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
