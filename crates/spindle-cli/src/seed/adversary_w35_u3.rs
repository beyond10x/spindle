//! Adversary cases of wave 35 U3 (`story:unknown-commit-in-seed-and-retries`, D5 A): a seed
//! entry whose store cannot say whether its commit landed is taken as done, its request id
//! remembered, on the paths the unit's own cases leave out: a later entry of the same start that
//! repeats its request id, a restart that resumes after it, and an entry that was rejected before
//! and whose resend meets an unknown outcome.
//!
//! The seed runs on the host's fixture `notebooks` (one in-process component, `desk`), whose
//! store is a memory store that fails every write, on a `--state` directory's marker.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Stores};
use spindle_ingress::SeedState;
use spindle_kernel::{Change, MemoryStore, Removal, Scan, Store, StoreError, Stored, Write};

use super::{MARKER, Record, Recorded, Seeding, begin, load, recorded};

const UNKNOWN: &str = "commit outcome unknown; reconnect and resolve the same command identity";

/// Two entries that carry one request id.
const REPEATED: &str = r#"[
  {"command": "desk.notebooks.OpenNotebook", "input": {"title": "Field notes"}, "request_id": "r-1"},
  {"command": "desk.notebooks.OpenNotebook", "input": {"title": "Field notes"}, "request_id": "r-1"}
]"#;

/// One entry.
const ONE: &str = r#"[{"command": "desk.notebooks.OpenNotebook", "input": {"title": "Field notes"}, "request_id": "r-1"}]"#;

fn unknown() -> StoreError {
    StoreError::Unknown(UNKNOWN.to_owned())
}

fn backend() -> StoreError {
    StoreError::Backend("the disk is full".to_owned())
}

/// A memory store whose every write fails with the error `failing` makes, counting the writes.
struct Failing {
    inner: MemoryStore,
    failing: fn() -> StoreError,
    writes: Arc<AtomicUsize>,
}

impl Failing {
    fn fail(&self) -> StoreError {
        self.writes.fetch_add(1, Ordering::SeqCst);
        (self.failing)()
    }
}

impl Store for Failing {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.inner.load(entity, identity)
    }

    fn commit(&mut self, _change: &Change) -> Result<(), StoreError> {
        Err(self.fail())
    }

    fn commit_all(&mut self, _writes: &[Write]) -> Result<(), StoreError> {
        Err(self.fail())
    }

    fn remove(&mut self, _removal: &Removal) -> Result<(), StoreError> {
        Err(self.fail())
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        self.inner.scan(entity)
    }
}

fn elsewhere() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"elsewhere\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"elsewhere\"]\n",
        "\"store.ephemeral\" = [\"elsewhere\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "clock = [\"system\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
    ))
    .expect("the environment parses")
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../spindle-host/tests/fixtures/notebooks")
}

/// A host whose store fails every write with `failing`, counted in `writes`, and the seed of
/// `file` begun on the state `state`, nothing submitted yet.
fn begun(
    state: &Path,
    file: &Path,
    failing: fn() -> StoreError,
    writes: &Arc<AtomicUsize>,
) -> (Host, Seeding) {
    let ir = spindle_spec::load(&fixture())
        .expect("the notebooks fixture compiles")
        .ir;
    let store = Failing {
        inner: MemoryStore::default(),
        failing,
        writes: Arc::clone(writes),
    };
    let stores = Stores::from([("desk".to_owned(), Box::new(store) as Box<dyn Store>)]);
    let mut host = Host::supplied(ir, &elsewhere(), Arc::new(ManualClock::new()), None, stores)
        .unwrap_or_else(|error| panic!("the host opens on the supplied store: {error}"));
    let seed = load(file, host.ir()).expect("the seed file is the model's");
    let seeding = begin(
        seed,
        Record::State(state),
        &mut host,
        None,
        SeedState::new(1),
    )
    .expect("the seed begins");
    (host, seeding)
}

/// One start that submits the seed to its end.
fn finished(
    state: &Path,
    file: &Path,
    failing: fn() -> StoreError,
    writes: &Arc<AtomicUsize>,
) -> Seeding {
    let (mut host, mut seeding) = begun(state, file, failing, writes);
    seeding.finish(&mut host, || false);
    seeding
}

/// A `--state` directory and a seed file holding `text` in it.
fn state(text: &str) -> (tempfile::TempDir, PathBuf) {
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let state = tempfile::tempdir_in(scratch).expect("a state directory");
    let file = state.path().join("seed-file.json");
    std::fs::write(&file, text).expect("the seed file is written");
    (state, file)
}

fn marker(state: &Path) -> Recorded {
    recorded(&state.join(MARKER))
        .expect("the marker reads")
        .expect("a marker")
}

/// D5 A, "its request id remembered": a later entry of the same start that repeats the request
/// id of an entry whose outcome was unknown is not submitted again.
#[test]
fn a_repeat_of_an_unknown_entrys_request_id_is_not_submitted_again() {
    let (state, file) = state(REPEATED);
    let writes = Arc::new(AtomicUsize::new(0));
    let seeding = finished(state.path(), &file, unknown, &writes);

    assert_eq!(
        writes.load(Ordering::SeqCst),
        1,
        "the repeat is not submitted: {:?}",
        seeding.told
    );
    assert_eq!(seeding.counts.sent, 2);
    assert_eq!(seeding.counts.already_there, 1);
    assert_eq!(seeding.rejected, 1);
    let marker = marker(state.path());
    assert_eq!(marker.done, 2, "{marker:?}");
    assert!(marker.rejected.is_empty(), "{marker:?}");
}

/// D5 A across a restart: a start stopped after an entry whose outcome was unknown resumes with
/// its request id remembered, so the repeat after it is not submitted.
#[test]
fn the_request_id_of_an_unknown_entry_is_remembered_across_a_restart() {
    let (state, file) = state(REPEATED);
    let writes = Arc::new(AtomicUsize::new(0));
    {
        let (mut host, mut seeding) = begun(state.path(), &file, unknown, &writes);
        seeding.step(&mut host);
        assert!(seeding.pending(), "one entry is left");
    }
    let marker = marker(state.path());
    assert_eq!(marker.done, 1, "{marker:?}");
    assert!(marker.rejected.is_empty(), "{marker:?}");

    let resumed = finished(state.path(), &file, unknown, &writes);
    assert_eq!(
        writes.load(Ordering::SeqCst),
        1,
        "the resumed start does not submit the repeat: {:?}",
        resumed.told
    );
    assert_eq!(resumed.counts.sent, 1);
    assert_eq!(resumed.counts.already_there, 1);
    assert!(!resumed.failed(), "nothing was rejected in this start");
}

/// An entry the marker recorded rejected is sent again; where that resend meets an unknown
/// outcome the marker records it done and drops it from the rejected entries, so a third start
/// sends nothing.
#[test]
fn an_entry_rejected_before_whose_resend_is_unknown_is_not_sent_a_third_time() {
    let (state, file) = state(ONE);
    let writes = Arc::new(AtomicUsize::new(0));
    let first = finished(state.path(), &file, backend, &writes);
    assert!(first.failed());
    assert_eq!(
        marker(state.path())
            .rejected
            .into_iter()
            .collect::<Vec<_>>(),
        [1]
    );

    let second = finished(state.path(), &file, unknown, &writes);
    assert_eq!(
        writes.load(Ordering::SeqCst),
        2,
        "the rejected entry is sent again"
    );
    assert_eq!(second.rejected, 1);
    assert!(second.failed());
    let marker = marker(state.path());
    assert_eq!(marker.done, 1, "{marker:?}");
    assert!(
        marker.rejected.is_empty(),
        "an unknown outcome is no rejection the marker keeps: {marker:?}"
    );

    let third = finished(state.path(), &file, unknown, &writes);
    assert_eq!(
        writes.load(Ordering::SeqCst),
        2,
        "the third start sends nothing"
    );
    assert_eq!(third.counts.sent, 0);
    assert!(!third.failed());
}
