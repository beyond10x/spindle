//! Adversary cases of wave 35 U3 (`story:unknown-commit-in-seed-and-retries`): a bound command
//! whose store cannot say whether its commit landed ([`StoreError::Unknown`]) is not sent again,
//! on the paths the unit's own cases leave out: a binding that escalates on a failure (D4 A), a
//! per-refusal policy whose fallback retries a failure, an unknown outcome met after another store
//! error, and a replay whose own run meets another error.
//!
//! The stores are memory stores whose writes of one entity fail with the errors a script names,
//! one per write, the last repeated; every other write is kept.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Attempted, Cause, Escalation, Host, ManualClock, RETRY_ATTEMPTS, Stores};
use spindle_kernel::{
    Change, DeadLetter, External, MemoryStore, Removal, Scan, Store, StoreError, Stored,
    Write as Written,
};

const UNKNOWN: &str = "commit outcome unknown; reconnect and resolve the same command identity";

fn unknown() -> StoreError {
    StoreError::Unknown(UNKNOWN.to_owned())
}

fn backend() -> StoreError {
    StoreError::Backend("the disk is full".to_owned())
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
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

/// A maker of the error one write meets.
type Failure = fn() -> StoreError;

/// The errors the writes of the failing entity meet, one per write; the last is repeated.
#[derive(Clone)]
struct Script(Arc<Mutex<VecDeque<Failure>>>);

impl Script {
    fn new(errors: &[Failure]) -> Self {
        Self(Arc::new(Mutex::new(errors.iter().copied().collect())))
    }

    fn then(&self, errors: &[Failure]) {
        let mut script = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        script.clear();
        script.extend(errors.iter().copied());
    }

    fn next(&self) -> StoreError {
        let mut script = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let error = if script.len() > 1 {
            script.pop_front()
        } else {
            script.front().copied()
        };
        error.expect("a script names at least one error")()
    }
}

/// A memory store whose every write of `entity` fails as `script` says, counting those writes.
struct Failing {
    inner: MemoryStore,
    entity: &'static str,
    script: Script,
    writes: Arc<AtomicU32>,
}

impl Failing {
    fn fail(&self) -> StoreError {
        self.writes.fetch_add(1, Ordering::SeqCst);
        self.script.next()
    }
}

impl Store for Failing {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.inner.load(entity, identity)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        if change.entity == self.entity {
            return Err(self.fail());
        }
        self.inner.commit(change)
    }

    fn commit_all(&mut self, writes: &[Written]) -> Result<(), StoreError> {
        let failing = writes
            .iter()
            .any(|write| matches!(write, Written::Commit(change) if change.entity == self.entity));
        if failing {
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

/// A host of the fixture `name`, the store of `failing` failing every write of `entity` as
/// `script` says, every other component on a memory store, and every external question answered
/// no, so each command takes its outcome that writes.
fn host(
    name: &str,
    (failing, entity): (&str, &'static str),
    others: &[&str],
    script: &Script,
) -> (Host, Arc<AtomicU32>) {
    let ir = spindle_spec::load(&fixture(name))
        .expect("the fixture compiles")
        .ir;
    let writes = Arc::new(AtomicU32::new(0));
    let mut stores = Stores::new();
    stores.insert(
        failing.to_owned(),
        Box::new(Failing {
            inner: MemoryStore::default(),
            entity,
            script: script.clone(),
            writes: Arc::clone(&writes),
        }) as Box<dyn Store>,
    );
    for other in others {
        stores.insert(
            (*other).to_owned(),
            Box::new(MemoryStore::default()) as Box<dyn Store>,
        );
    }
    let no = |_: &External<'_>| -> Result<bool, String> { Ok(false) };
    let host = Host::supplied(
        ir,
        &elsewhere(),
        Arc::new(ManualClock::new()),
        Some(Box::new(no)),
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

fn filing(script: &Script, fixture: &str) -> (Host, Arc<AtomicU32>) {
    host(
        fixture,
        ("ledger", "filing.ledger.Entry"),
        &["desk"],
        script,
    )
}

fn file(host: &mut Host) -> spindle_host::Report {
    host.submit("filing.desk.File", object(json!({"filing_id": "f-1"})))
        .expect("the filing is taken")
}

/// D4 A: a binding whose `on_failure` escalates still escalates a command whose commit outcome is
/// unknown, once, and keeps no dead letter of it; the command is reported unknown.
#[test]
fn an_escalating_binding_still_escalates_on_an_unknown_outcome() {
    let script = Script::new(&[unknown]);
    let (mut host, writes) = filing(&script, "adversary-w35-u3");
    let report = file(&mut host);

    assert_eq!(writes.load(Ordering::SeqCst), 1, "{report:?}");
    assert_eq!(report.failed.len(), 1, "{report:?}");
    let failed = &report.failed[0];
    assert_eq!(failed.command, "filing.ledger.Record", "{failed:?}");
    assert_eq!(failed.attempts, 1, "{failed:?}");
    assert!(failed.unknown, "{failed:?}");
    assert_eq!(
        failed.dead_letter, None,
        "an escalated command is no dead letter"
    );
    assert_eq!(report.escalated.len(), 1, "it still escalates: {report:?}");
    let escalated = &report.escalated[0];
    assert_eq!(escalated.binding, "record-filing");
    assert_eq!(escalated.event, "filing.ledger.Stuck");
    assert_eq!(
        escalated.escalation,
        Escalation::Published(object(json!({"filing_id": "f-1"})))
    );
    assert_eq!(
        host.dead_letters().expect("the dead letters read"),
        Vec::new()
    );
}

/// A per-refusal policy (`ship-on-order`: drop `cancelled`, escalate `no-address` and
/// `oversize`, retry every other) retries a failure through its fallback; an unknown outcome is
/// not retried there either, and is kept marked. The paired run with another store error shows
/// the fallback does retry a failure, so the first half is not vacuous.
#[test]
fn a_refusal_policy_whose_fallback_retries_stops_on_an_unknown_outcome() {
    let place = |host: &mut Host| {
        host.submit(
            "depot.orders.PlaceOrder",
            object(json!({"order_id": "o-1"})),
        )
        .expect("the order is placed")
    };
    let shipping = ("shipping", "depot.shipping.Shipment");

    let otherwise = Script::new(&[backend]);
    let (mut host_b, writes_b) = host("escalation", shipping, &["orders"], &otherwise);
    let report = place(&mut host_b);
    assert_eq!(report.failed.len(), 1, "{report:?}");
    assert_eq!(report.failed[0].attempts, RETRY_ATTEMPTS, "{report:?}");
    assert_eq!(writes_b.load(Ordering::SeqCst), RETRY_ATTEMPTS);

    let script = Script::new(&[unknown]);
    let (mut host, writes) = host("escalation", shipping, &["orders"], &script);
    let report = place(&mut host);
    assert_eq!(report.failed.len(), 1, "{report:?}");
    let failed = &report.failed[0];
    assert_eq!(failed.attempts, 1, "not sent again: {failed:?}");
    assert!(failed.unknown, "{failed:?}");
    assert_eq!(writes.load(Ordering::SeqCst), 1);
    assert!(report.escalated.is_empty(), "{report:?}");
    let counters = host.counters("shipping").expect("shipping runs");
    assert_eq!(
        counters.value("binding.ship-on-order.exhausted"),
        Some(0),
        "an unknown outcome is no exhausted retry"
    );
    let kept = host.dead_letters().expect("the dead letters read");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].letter.attempts, 1);
    assert!(kept[0].letter.unknown, "{kept:?}");
}

/// A retry whose first attempt met another store error and whose second met an unknown outcome
/// stops at the second: two attempts, no exhausted retry, the letter marked unknown.
#[test]
fn a_retry_that_meets_an_unknown_outcome_after_another_error_stops_there() {
    let script = Script::new(&[backend, unknown]);
    let (mut host, writes) = filing(&script, "retry");
    let report = file(&mut host);

    assert_eq!(report.failed.len(), 1, "{report:?}");
    let failed = &report.failed[0];
    assert_eq!(failed.attempts, 2, "{failed:?}");
    assert!(failed.unknown, "{failed:?}");
    assert_eq!(writes.load(Ordering::SeqCst), 2);
    let counters = host.counters("ledger").expect("the ledger runs");
    assert_eq!(counters.value("binding.record-filing.attempted"), Some(2));
    assert_eq!(counters.value("binding.record-filing.exhausted"), Some(0));
    let kept = host.dead_letters().expect("the dead letters read");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].letter.attempts, 2);
    assert!(kept[0].letter.unknown, "{kept:?}");
}

/// The mark belongs to the last attempt, not to the letter: a marked letter whose replay meets
/// another store error is kept again unmarked, and an unmarked one whose replay meets an unknown
/// outcome is kept again marked.
#[test]
fn a_replay_marks_its_new_letter_by_its_own_run() {
    let script = Script::new(&[unknown]);
    let (mut host, _) = filing(&script, "retry");
    file(&mut host);
    let kept = host.dead_letters().expect("the dead letters read");
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].letter.unknown, "{kept:?}");

    script.then(&[backend]);
    let replayed = host
        .replayed("ledger", kept[0].id)
        .expect("the replay runs")
        .expect("the letter waits");
    let Attempted::Failed(failed) = &replayed.own else {
        panic!("the replay failed: {:?}", replayed.own);
    };
    assert!(!failed.unknown, "{failed:?}");
    assert_eq!(failed.attempts, 1, "a replay runs once: {failed:?}");
    assert_eq!(
        failed.cause,
        Cause::Delivered {
            binding: "record-filing".to_owned()
        }
    );
    let again = host.dead_letters().expect("the dead letters read");
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(failed.dead_letter, Some(again[0].id));
    assert!(!again[0].letter.unknown, "{again:?}");

    script.then(&[unknown]);
    let replayed = host
        .replayed("ledger", again[0].id)
        .expect("the replay runs")
        .expect("the letter waits");
    let Attempted::Failed(failed) = &replayed.own else {
        panic!("the replay failed: {:?}", replayed.own);
    };
    assert!(failed.unknown, "{failed:?}");
    let last = host.dead_letters().expect("the dead letters read");
    assert_eq!(last.len(), 1, "{last:?}");
    assert!(last[0].letter.unknown, "{last:?}");
}
