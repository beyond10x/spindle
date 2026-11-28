//! A bound command under `on_failure: retry` whose store cannot say whether its commit landed
//! ([`StoreError::Unknown`], as eventlog's `UnknownCommit` once the PostgreSQL store's deadline
//! fired after COMMIT was sent) is not sent again: it is attempted once, counted as no exhausted
//! retry, and kept as a dead letter marked unknown
//! (`story:unknown-commit-in-seed-and-retries`, D1 A). Any other store error keeps today's
//! retries.
//!
//! The fixture `filing` files with `desk`, whose `File` publishes `Filed`; `record-filing`
//! (`on_failure: retry`) carries it to the ledger's `Record`, whose outcome `recorded` writes an
//! entry, and `log-note` carries `Noted` to `Log`, which writes a note. The ledger's store fails
//! every write of an entry with the error a test names and keeps every other write, as the
//! desk's keeps its own.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Cause, Host, ManualClock, RETRY_ATTEMPTS, Stores};
use spindle_kernel::{
    Change, DeadLetter, External, MemoryStore, Removal, Scan, Store, StoreError, Stored,
    Write as Written,
};

const RECORD: &str = "filing.ledger.Record";
const BINDING: &str = "record-filing";
const ENTRY: &str = "filing.ledger.Entry";
/// What eventlog's `UnknownCommit` reads, as the PostgreSQL store's deadline fires after COMMIT.
const UNKNOWN: &str = "commit outcome unknown; reconnect and resolve the same command identity";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/retry")
}

/// An environment whose only stores are `elsewhere`, which this host has none of its own for.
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
        "\"external.*\" = [\"operator-prompt\"]\n",
    ))
    .expect("the environment parses")
}

/// A memory store whose every write of a ledger entry fails with the error `failing` makes,
/// counting those writes; it keeps every other write, and dead letters, as the memory store does.
struct Failing {
    inner: MemoryStore,
    failing: fn() -> StoreError,
    writes: Arc<AtomicU32>,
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

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        if change.entity == ENTRY {
            return Err(self.fail());
        }
        self.inner.commit(change)
    }

    fn commit_all(&mut self, writes: &[Written]) -> Result<(), StoreError> {
        let entry = writes
            .iter()
            .any(|write| matches!(write, Written::Commit(change) if change.entity == ENTRY));
        if entry {
            return Err(self.fail());
        }
        self.inner.commit_all(writes)
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.inner.remove(removal)
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        self.inner.scan(entity)
    }

    fn keep_dead_letter(&mut self, letter: &DeadLetter) -> Result<u64, StoreError> {
        self.inner.keep_dead_letter(letter)
    }

    fn dead_letters(&mut self) -> Result<Vec<(u64, DeadLetter)>, StoreError> {
        self.inner.dead_letters()
    }

    fn take_dead_letter(&mut self, id: u64) -> Result<Option<DeadLetter>, StoreError> {
        self.inner.take_dead_letter(id)
    }

    fn last_dead_letter_id(&mut self) -> Result<u64, StoreError> {
        self.inner.last_dead_letter_id()
    }
}

/// The filing host, its ledger's store failing every write of an entry with `failing`, and the
/// count of those writes. The ledger takes every entry: `Record` answers `recorded`.
fn host(failing: fn() -> StoreError) -> (Host, Arc<AtomicU32>) {
    let ir = spindle_spec::load(&fixture())
        .expect("the retry fixture compiles")
        .ir;
    let writes = Arc::new(AtomicU32::new(0));
    let ledger = Failing {
        inner: MemoryStore::default(),
        failing,
        writes: Arc::clone(&writes),
    };
    let stores = Stores::from([
        (
            "desk".to_owned(),
            Box::new(MemoryStore::default()) as Box<dyn Store>,
        ),
        ("ledger".to_owned(), Box::new(ledger) as Box<dyn Store>),
    ]);
    let takes = |question: &External<'_>| -> Result<bool, String> {
        assert_eq!((question.command, question.outcome), (RECORD, "held"));
        Ok(false)
    };
    let host = Host::supplied(
        ir,
        &elsewhere(),
        Arc::new(ManualClock::new()),
        Some(Box::new(takes)),
        stores,
    )
    .unwrap_or_else(|error| panic!("the host opens on the supplied stores: {error}"));
    (host, writes)
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn file(host: &mut Host) -> spindle_host::Report {
    host.submit("filing.desk.File", object(json!({"filing_id": "f-1"})))
        .expect("the filing is taken")
}

#[test]
fn a_bound_command_whose_commit_is_unknown_is_tried_once_and_kept_marked_unknown() {
    let (mut host, writes) = host(|| StoreError::Unknown(UNKNOWN.to_owned()));
    let report = file(&mut host);

    assert_eq!(report.failed.len(), 1, "{report:?}");
    let failed = &report.failed[0];
    assert_eq!(failed.command, RECORD, "{failed:?}");
    assert_eq!(
        failed.cause,
        Cause::Delivered {
            binding: BINDING.to_owned()
        }
    );
    assert_eq!(failed.attempts, 1, "not sent again: {failed:?}");
    assert!(failed.unknown, "its outcome is unknown: {failed:?}");
    assert_eq!(
        writes.load(Ordering::SeqCst),
        1,
        "one write reached the store"
    );
    let counters = host.counters("ledger").expect("the ledger runs");
    assert_eq!(
        counters.value(&format!("binding.{BINDING}.attempted")),
        Some(1)
    );
    assert_eq!(
        counters.value(&format!("binding.{BINDING}.exhausted")),
        Some(0),
        "an unknown outcome is no exhausted retry"
    );

    let kept = host.dead_letters().expect("the dead letters read");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(failed.dead_letter, Some(kept[0].id), "{report:?}");
    assert_eq!(kept[0].component, "ledger");
    assert_eq!(kept[0].letter.command, RECORD);
    assert_eq!(kept[0].letter.attempts, 1);
    assert_eq!(kept[0].letter.error, "store");
    assert!(kept[0].letter.unknown, "kept marked unknown: {kept:?}");
}

#[test]
fn a_bound_command_whose_store_fails_otherwise_is_retried_as_before() {
    let (mut host, writes) = host(|| StoreError::Backend("the disk is full".to_owned()));
    let report = file(&mut host);

    assert_eq!(report.failed.len(), 1, "{report:?}");
    let failed = &report.failed[0];
    assert_eq!(failed.command, RECORD, "{failed:?}");
    assert_eq!(failed.attempts, RETRY_ATTEMPTS, "retried: {failed:?}");
    assert!(!failed.unknown, "{failed:?}");
    assert_eq!(writes.load(Ordering::SeqCst), RETRY_ATTEMPTS);
    let counters = host.counters("ledger").expect("the ledger runs");
    assert_eq!(
        counters.value(&format!("binding.{BINDING}.exhausted")),
        Some(1)
    );

    let kept = host.dead_letters().expect("the dead letters read");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].letter.attempts, RETRY_ATTEMPTS);
    assert!(!kept[0].letter.unknown, "no mark: {kept:?}");
}
