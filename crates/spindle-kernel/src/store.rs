//! Where instances rest between commands.
//!
//! The kernel reads one instance, decides, and commits one [`Change`] to that instance: the
//! runtime default of § 3a, one command on one instance. A set outcome (`instances:`), and an
//! outcome with secondary effects (`affects:`) with its subject, writes every row it changes in one
//! [`Store::commit_all`]. A store never decides anything; it holds rows and the events that
//! changed them.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Event;

/// One instance of an entity: the lifecycle state it holds and its stored fields.
///
/// The identity is the key it is stored under, not a field. A field holding nothing is absent
/// from `fields`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// The lifecycle state.
    pub state: String,
    /// The stored fields, by name.
    pub fields: BTreeMap<String, Value>,
}

/// A row as the store holds it, with the version a later commit must name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// The row.
    pub row: Row,
    /// The version a later commit must name; it grows with every change.
    pub version: u64,
}

/// What one command did to one instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The entity, by qualified name.
    pub entity: String,
    /// The instance's identity.
    pub identity: Value,
    /// The version read before deciding, or `None` for an instance the command creates. A store
    /// refuses the change when the instance moved in between.
    pub expected: Option<u64>,
    /// The row after the command.
    pub row: Row,
    /// The events the command emitted, in order.
    pub events: Vec<Event>,
    /// Each entity the command decided on by scanning it, at the version the scan answered: a
    /// store refuses the change when another write of that entity landed in between.
    pub scanned: Vec<Scanned>,
}

/// An entity a command scanned before it decided, at the version [`Store::scan`] answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scanned {
    /// The entity, by qualified name.
    pub entity: String,
    /// The entity's version the scan answered.
    pub version: u64,
}

/// What [`Store::scan`] reads: every instance of an entity, and the entity's version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Every instance, each with its identity, ordered by the identity's canonical JSON text.
    pub rows: Vec<(Value, Stored)>,
    /// The entity's version: it grows with every write of an instance of the entity, so a
    /// [`Change`] conditioned on it ([`Change::scanned`]) is refused once another landed.
    pub version: u64,
}

impl IntoIterator for Scan {
    type Item = (Value, Stored);
    type IntoIter = std::vec::IntoIter<(Value, Stored)>;

    fn into_iter(self) -> Self::IntoIter {
        self.rows.into_iter()
    }
}

/// One command removing one instance: `deletes:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    /// The entity, by qualified name.
    pub entity: String,
    /// The instance's identity.
    pub identity: Value,
    /// The version read before deciding. A store refuses the removal when the instance moved in
    /// between.
    pub expected: u64,
    /// The events the command emitted, in order.
    pub events: Vec<Event>,
    /// Each entity the command decided on by scanning it, at the version the scan answered, as
    /// [`Change::scanned`]: a store refuses the removal when another write of that entity landed
    /// in between.
    pub scanned: Vec<Scanned>,
}

/// One write of several a command makes together ([`Store::commit_all`]): a set outcome's change
/// or removal of one row it selected, or an outcome's own subject or a row its secondary effects
/// (`affects:`) selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    /// The instance rests on, holding this.
    Commit(Change),
    /// The instance is removed.
    Remove(Removal),
}

impl Write {
    /// The entity and identity of the instance written.
    pub(crate) fn instance(&self) -> (&str, &Value) {
        match self {
            Self::Commit(change) => (&change.entity, &change.identity),
            Self::Remove(removal) => (&removal.entity, &removal.identity),
        }
    }

    /// The version the write names: `None` for a creation.
    pub(crate) fn expected(&self) -> Option<u64> {
        match self {
            Self::Commit(change) => change.expected,
            Self::Remove(removal) => Some(removal.expected),
        }
    }

    /// The entities the write is conditioned on, each at the version it was scanned at.
    pub fn scanned(&self) -> &[Scanned] {
        match self {
            Self::Commit(change) => &change.scanned,
            Self::Remove(removal) => &removal.scanned,
        }
    }
}

/// The command the writes a store commits are made for, as a writer attributes them
/// ([`Store::attribute`]) and each event it committed answers it ([`Committed::origin`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The command, by qualified name.
    pub command: String,
    /// Where the command falls among every command its writer ran: a host numbers the commands
    /// of every component in one order, so the events of its components' stores merge back into
    /// the order it published them.
    pub sequence: u64,
    /// What caused the command: the caller of the request or seed entry that sent it, or the
    /// binding that ran it. `None` where the writer named no cause, and for every write a release
    /// before 0.23.0 stored, which stored none.
    pub cause: Option<Provenance>,
}

/// What caused a command, as the events it committed record it ([`Origin::cause`]).
///
/// Stored as JSON, tagged by `kind`: `{"kind": "request", "actor", "attributes", "request"}`,
/// `{"kind": "seed", "digest", "actor", "attributes", "request"}`, `{"kind": "tick", "binding"}`
/// and `{"kind": "binding", "binding", "trigger"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Provenance {
    /// A request sent it: an HTTP request, a line a run read, a call of the host.
    Request(Sender),
    /// An entry of the seed a run submits at its start sent it.
    Seed {
        /// The seed: `sha256:` and the hexadecimal SHA-256 of its file's bytes, never its path.
        digest: String,
        /// The entry's actor, caller and `request_id`.
        #[serde(flatten)]
        sender: Sender,
    },
    /// A periodic binding fell due.
    Tick {
        /// The binding.
        binding: String,
    },
    /// An event binding carried it from the command that published the event.
    Binding {
        /// The binding.
        binding: String,
        /// What caused the command whose event the binding carried, followed back past every
        /// binding to the request, seed entry or tick that started the chain, so never itself a
        /// binding's; `None` where it is not known: in a run split over processes, the event
        /// came from another process.
        trigger: Option<Box<Provenance>>,
    },
}

impl Provenance {
    /// What a binding's command that an event of a command caused by this carried records as its
    /// trigger: this, or, for a binding's command, its own trigger.
    pub fn trigger(&self) -> Option<Provenance> {
        match self {
            Self::Binding { trigger, .. } => trigger.as_deref().cloned(),
            other => Some(other.clone()),
        }
    }

    /// The caller this names: a request's or seed entry's, or a binding's trigger's.
    pub fn sender(&self) -> Option<&Sender> {
        match self {
            Self::Request(sender) | Self::Seed { sender, .. } => Some(sender),
            Self::Tick { .. } => None,
            Self::Binding { trigger, .. } => trigger.as_deref().and_then(Self::sender),
        }
    }
}

/// Who sent a request or a seed entry ([`Provenance`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sender {
    /// The actor it was sent as, by qualified name; `None` for no actor.
    pub actor: Option<String>,
    /// The caller's attributes, as sent; empty for none.
    #[serde(default)]
    pub attributes: serde_json::Map<String, Value>,
    /// The request's id: the one an ingress minted for an HTTP request, or a seed entry's
    /// `request_id`; `None` where the request carried none.
    pub request: Option<String>,
}

impl Sender {
    /// A request id no other request carries: a random version 4 UUID, as text. What an ingress
    /// mints for each HTTP request it answers.
    pub fn new_request() -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

/// One event a store committed, as [`Store::events_after`] answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Committed {
    /// Where the write that committed it stands in the store's commit order: every event of one
    /// write carries the same position, and a later write's is greater.
    pub position: u64,
    /// The command its write was attributed to, or `None` for a write attributed to none.
    pub origin: Option<Origin>,
    /// The outcome the command took, as named to the store before its write
    /// ([`Store::outcome`]); `None` where none was named, and for every write a release before
    /// 0.23.0 stored.
    pub outcome: Option<String>,
    /// Each instance its write wrote, by entity (qualified name) and identity, each once,
    /// ordered by entity and then by the identity's canonical JSON text ([`instances_of`]):
    /// every instance of a group of writes ([`Store::commit_all`]). Empty for events no row
    /// carried ([`Store::commit_events`]), and for every write a release before 0.23.0 stored,
    /// which named none.
    pub instances: Vec<(String, Value)>,
    /// The event and its payload.
    pub event: Event,
}

/// One command a binding or a periodic binding invoked whose last attempt was refused or did not
/// execute, and that its binding did not escalate: kept by the store of the component that
/// accepts it ([`Store::keep_dead_letter`]) so that it can be run once more
/// (`story:dead-letters-kept-and-replayed`). It is no event: [`Store::events_after`] never
/// answers it. Its input is kept for that run alone; what lists a dead letter names no value of
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadLetter {
    /// The binding that invoked the command.
    pub binding: String,
    /// The qualified event the binding carried; `None` for a periodic binding's command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// The qualified command.
    pub command: String,
    /// The input its last attempt was sent.
    pub input: serde_json::Map<String, Value>,
    /// The refusing outcome of its last attempt; `None` where the kernel rejected it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// The qualified error the refusing outcome declares, or the kind of the kernel's error.
    pub error: String,
    /// How many times it was run, the last included.
    pub attempts: u32,
    /// Whether the store could not say whether its last attempt's commit landed
    /// ([`StoreError::Unknown`]): its effect may have been written, so it was not sent again,
    /// and an operator checks before replaying it
    /// (`story:unknown-commit-in-seed-and-retries`). Kept only where it is `true`, so a letter
    /// without it reads `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unknown: bool,
}

/// What a store that keeps no dead letters answers to [`Store::keep_dead_letter`].
fn no_dead_letters() -> StoreError {
    StoreError::Backend("this store keeps no dead letters".to_owned())
}

/// The instances `writes` write, as [`Committed::instances`] lists them: each once, ordered by
/// entity and then by the identity's canonical JSON text.
pub fn instances_of(writes: &[Write]) -> Vec<(String, Value)> {
    let mut seen = BTreeMap::new();
    for write in writes {
        let (entity, identity) = write.instance();
        seen.entry(key(entity, identity))
            .or_insert_with(|| identity.clone());
    }
    seen.into_iter()
        .map(|((entity, _), identity)| (entity, identity))
        .collect()
}

/// What a store that does not read back the events it commits answers to
/// [`Store::events_after`].
fn no_events() -> StoreError {
    StoreError::Backend("this store does not read back the events it commits".to_owned())
}

/// The identity a [`StoreError::Conflict`] names where a scanned entity moved, rather than one
/// instance.
pub const EVERY_INSTANCE: &str = "*";

/// The conflict a write conditioned on `scanned` meets where the entity stands at `actual`.
pub(crate) fn moved(scanned: &Scanned, actual: u64) -> StoreError {
    StoreError::Conflict {
        entity: scanned.entity.clone(),
        identity: EVERY_INSTANCE.to_owned(),
        expected: Some(scanned.version),
        actual: Some(actual),
    }
}

/// Why a store could not read or commit.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The instance moved between the read and the commit, or, with the identity
    /// [`EVERY_INSTANCE`], an entity the write was conditioned on ([`Write::scanned`]) moved
    /// between its scan and the commit; the versions are then the entity's.
    #[error("{entity} {identity} is at version {actual:?}, not {expected:?}")]
    Conflict {
        /// The entity.
        entity: String,
        /// The identity, as JSON.
        identity: String,
        /// The version the change named.
        expected: Option<u64>,
        /// The version the store holds.
        actual: Option<u64>,
    },
    /// The backing implementation failed.
    #[error("store: {0}")]
    Backend(String),
    /// The store did not answer within its deadline, as a write held behind a lock another
    /// session holds waits out its lock wait, before the write began to commit: nothing was
    /// written, and the same request may be sent again (`story:new-leader-write-while-old-paused`).
    #[error("store: {0}")]
    Busy(String),
    /// The store began to commit the write and cannot say whether it landed, as when its
    /// deadline fired after COMMIT was sent: the write may have landed, so a caller reads before
    /// it sends the same request again (`story:unknown-commit-answered-as-unknown`). Only the
    /// PostgreSQL store returns it.
    #[error("store: {0}")]
    Unknown(String),
}

/// The port the kernel reads and commits instances through.
pub trait Store {
    /// The instance of `entity` with this identity, if one exists.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError>;

    /// Records `change` atomically: the row and its events together, or neither.
    ///
    /// # Errors
    /// [`StoreError::Conflict`] when the instance is not at `change.expected`, or an entity of
    /// `change.scanned` is not at the version it names, and [`StoreError::Backend`] when the
    /// store cannot be written.
    /// [`StoreError::Busy`] answers a write the store refused before it began to commit, and
    /// [`StoreError::Unknown`] a write whose commit was sent but whose outcome is unknown: it may
    /// have landed.
    fn commit(&mut self, change: &Change) -> Result<(), StoreError>;

    /// Removes the instance `removal` names and records its events, atomically: once it returns,
    /// [`Store::load`] answers `None` for the identity, [`Store::scan`] leaves it out, and a later
    /// [`Change`] with `expected: None` may create it again.
    ///
    /// # Errors
    /// [`StoreError::Conflict`] when the instance is absent or not at `removal.expected`, or an
    /// entity of `removal.scanned` is not at the version it names, and [`StoreError::Backend`]
    /// when the store cannot be written.
    /// [`StoreError::Busy`] answers a write the store refused before it began to commit, and
    /// [`StoreError::Unknown`] a write whose commit was sent but whose outcome is unknown: it may
    /// have landed.
    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError>;

    /// Records every write of `writes`, in order, each with its events, atomically: all of them,
    /// or, where one is refused, none. Each names the version it read, as [`Store::commit`] and
    /// [`Store::remove`] do, and a later write of an instance an earlier one wrote names the
    /// version that one left. A write's scanned entities ([`Write::scanned`]), a removal's as a
    /// change's, are checked against their versions before any write lands.
    ///
    /// The memory, SQLite and IndexedDB stores write them in one transaction. This default, for a
    /// store that can write one instance at a time only, first refuses a write that names a
    /// version the store does not hold, writing nothing; it then writes each in turn, and where
    /// one is still refused (another writer moved it in between), writes back, with no events,
    /// every instance it already wrote, so the rows are as they were though their versions have
    /// grown. Such a store records the events of a write with it: a caller that keeps them on the
    /// last write records none unless every write landed.
    ///
    /// # Errors
    /// [`StoreError::Conflict`] when an instance is not at the version its write names, or a
    /// scanned entity is not at the version a write names for it, and [`StoreError::Backend`]
    /// when the store cannot be written.
    /// [`StoreError::Busy`] answers a write the store refused before it began to commit, and
    /// [`StoreError::Unknown`] a write whose commit was sent but whose outcome is unknown: it may
    /// have landed.
    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        one_at_a_time(self, writes)
    }

    /// Every instance of `entity`, each with its identity, ordered by the identity's canonical
    /// JSON text: one order on every store, whatever order the instances were written in. Each
    /// carries the row and the version [`Store::load`] would answer for it. The scan carries the
    /// entity's version too, read no later than the rows: a [`Change`] conditioned on it
    /// ([`Change::scanned`]) is refused once another write of the entity landed after the scan.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError>;

    /// How many instances each of `entities` holds, by entity: as many as [`Store::scan`] answers
    /// rows for. This default scans each entity in turn; a store that holds every entity's rows
    /// at once (SQLite folds its feed into them) counts them in one read.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn counts(&mut self, entities: &[String]) -> Result<BTreeMap<String, usize>, StoreError> {
        entities
            .iter()
            .map(|entity| Ok((entity.clone(), self.scan(entity)?.rows.len())))
            .collect()
    }

    /// A handle that reads what this store commits from any thread while its one writer goes on
    /// ([`Reading`]); `None`, the default, for a store only its writer reads, whose reads then
    /// wait for the writer. The memory and SQLite stores give one.
    fn reading(&mut self) -> Option<Arc<dyn Reading>> {
        None
    }

    /// Attributes the writes that follow to `origin`, until attributed again: each event they
    /// commit is read back with it ([`Committed::origin`]). `None` attributes them to no command.
    /// This default, for a store that does not read back its events, keeps nothing; a store that
    /// wraps another hands it on.
    fn attribute(&mut self, origin: Option<Origin>) {
        let _ = origin;
    }

    /// Names `outcome`, the outcome the command the writes are attributed to took, for the
    /// writes that follow until the store is attributed again ([`Store::attribute`], which names
    /// none): each event they commit is read back with it ([`Committed::outcome`]). The kernel
    /// names it before it commits the outcome's writes. This default, for a store that does not
    /// read back its events, keeps nothing; a store that wraps another hands it on.
    fn outcome(&mut self, outcome: &str) {
        let _ = outcome;
    }

    /// Records `events`, which a command emitted with no row to write them with (an outcome
    /// without a subject, one that preserves its subject, a set outcome that selected no row), as
    /// one write of its own: read back with the events the store committed
    /// ([`Store::events_after`]), at a position of its own, attributed as the writes are. No
    /// instance moves. Like a write group ([`Write::scanned`]), it is conditioned on `scanned`,
    /// each entity the command decided on by scanning it at the version the scan answered: where
    /// another write of one landed in between, nothing is recorded. A store that conditions a
    /// write by appending to the entity's version (SQLite, PostgreSQL) moves it, as
    /// [`Store::commit_all`] does. No events is no write: nothing is recorded or checked.
    ///
    /// This default, for a store that does not read back its events, keeps nothing and checks
    /// each entity of `scanned` by scanning it.
    ///
    /// # Errors
    /// [`StoreError::Conflict`] when an entity of `scanned` is not at the version it names, and
    /// [`StoreError::Backend`] when the store cannot be written.
    /// [`StoreError::Busy`] answers a write the store refused before it began to commit, and
    /// [`StoreError::Unknown`] a write whose commit was sent but whose outcome is unknown: it may
    /// have landed.
    fn commit_events(&mut self, events: &[Event], scanned: &[Scanned]) -> Result<(), StoreError> {
        if events.is_empty() {
            return Ok(());
        }
        for scanned in scanned {
            let actual = self.scan(&scanned.entity)?.version;
            if actual != scanned.version {
                return Err(moved(scanned, actual));
            }
        }
        Ok(())
    }

    /// Forgets every event committed so far, as the store records it: from now on
    /// [`Store::events_after`] answers only the events committed after this, after a restart too.
    /// What a reset that empties a store in place records. Positions go on growing.
    ///
    /// This default, for a store that does not read back its events, keeps nothing to forget.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be written.
    fn forget_events(&mut self) -> Result<(), StoreError> {
        Ok(())
    }

    /// The events committed by the writes after the one at `position`, in commit order, each
    /// with its write's position and origin, write by write up to the one that brings them to
    /// `limit` ([`whole_writes`]); `0` reads from the first event, and `usize::MAX` reads every
    /// one. The events of one write are read together or not at all, so a write of more than
    /// `limit` events is read whole, and a refused write committed none. Fewer than `limit` are
    /// answered only where no event is left after them, so a caller reads on from the last
    /// position answered until it has as many as it needs.
    ///
    /// The read answers every event this store committed before it, as its reading handle's
    /// does. An event another writer committed to the same tables may be answered later than its
    /// commit (PostgreSQL publishes an event only once every transaction older than its write
    /// has ended), but never after an event committed later: a caller reading on from the last
    /// position answered never passes one. A store that cannot answer its own writes within a
    /// bound fails the read rather than answer fewer.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or, this default, does not read back
    /// the events it commits.
    fn events_after(&mut self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        let _ = (position, limit);
        Err(no_events())
    }

    /// A position at or past every write that committed an event so far, read without reading
    /// any event: [`Store::events_after`] it answers none of the events committed so far and
    /// every one committed after. `0` for a store that never committed one. "So far" holds as
    /// [`Store::events_after`] answers: every write of this store before the call, and those of
    /// another writer of the same tables once the store answers them.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or, this default, does not read back
    /// the events it commits.
    fn events_head(&mut self) -> Result<u64, StoreError> {
        Err(no_events())
    }

    /// The id of the log of events this store keeps, never `0`, as long as the positions
    /// [`Store::events_after`] reads go on from one another: the same for every process that
    /// opens the same log, a different one for a store that starts its positions over (a new
    /// memory store, a SQLite file created again). `0` where the store names none: this
    /// default, and a log that holds no event yet.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn events_id(&mut self) -> Result<u64, StoreError> {
        Ok(0)
    }

    /// The egress cursor of the `[http.<name>]` call `call`: the position ([`Committed::position`])
    /// of the last write whose events a served run posted to it, as [`Store::egress_posted`] last
    /// saved it; `0` where none was saved. Read back after a restart.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or, this default, keeps no cursor.
    fn egress_position(&mut self, call: &str) -> Result<u64, StoreError> {
        let _ = call;
        Err(no_cursor())
    }

    /// Saves `position` as the egress cursor of the call `call` ([`Store::egress_position`]). The
    /// cursor is kept in the store's own log, and is no event [`Store::events_after`] reads.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be written, or, this default, keeps no
    /// cursor.
    fn egress_posted(&mut self, call: &str, position: u64) -> Result<(), StoreError> {
        let _ = (call, position);
        Err(no_cursor())
    }

    /// The delivery cursor of the component this store holds: the position
    /// ([`Committed::position`]) up to which every `at_least_once` envelope the component sent was
    /// acknowledged, as [`Store::delivered`] last saved it; `None` where none was ever saved. Read
    /// back after a restart (`story:committed-events-survive-restart`), and by a served run, which
    /// keeps a cursor it finds. This default, a store that keeps none, holds none.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn delivery_position(&mut self) -> Result<Option<u64>, StoreError> {
        Ok(None)
    }

    /// Saves `position` as the delivery cursor ([`Store::delivery_position`]); a later save wins.
    /// The cursor is kept in the store's own log, and is no event [`Store::events_after`] reads.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be written, or, this default, keeps no
    /// cursor.
    fn delivered(&mut self, position: u64) -> Result<(), StoreError> {
        let _ = position;
        Err(no_delivery_cursor())
    }

    /// Keeps `letter` as a dead letter, after a restart too where the store keeps its state, and
    /// answers its id: never `0`, and greater than every id this store answered before, a dead
    /// letter's it forgot included. A dead letter is no event ([`Store::events_after`] never
    /// answers it); [`Store::forget_events`] forgets it with the events.
    ///
    /// This default, for a store that keeps no dead letters, keeps nothing.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be written, or, this default, keeps no dead
    /// letters.
    fn keep_dead_letter(&mut self, letter: &DeadLetter) -> Result<u64, StoreError> {
        let _ = letter;
        Err(no_dead_letters())
    }

    /// Every dead letter kept since the store last forgot its events and not taken
    /// ([`Store::take_dead_letter`]), each with its id, by id. This default keeps none.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn dead_letters(&mut self) -> Result<Vec<(u64, DeadLetter)>, StoreError> {
        Ok(Vec::new())
    }

    /// Takes the dead letter `id` for its replay: once this returns it, the store records it
    /// taken, after a restart too, and neither lists nor answers it again. `None` where no dead
    /// letter with this id waits: never kept, taken already, or forgotten. This default keeps
    /// none.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read or written.
    fn take_dead_letter(&mut self, id: u64) -> Result<Option<DeadLetter>, StoreError> {
        let _ = id;
        Ok(None)
    }

    /// An id no smaller than any this store answered for a dead letter
    /// ([`Store::keep_dead_letter`]), forgotten ones included; `0` where it answered none. What a
    /// reset that replaces the store with an empty one hands that one
    /// ([`Store::continue_dead_letter_ids`]). This default, for a store that keeps no dead
    /// letters, answers `0`.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn last_dead_letter_id(&mut self) -> Result<u64, StoreError> {
        Ok(0)
    }

    /// Makes every id this store answers for a dead letter from now on greater than `after`, an
    /// id the store it replaces answered ([`Store::last_dead_letter_id`]), so a replay naming a
    /// dead letter the replaced store kept finds none here. The ids already answered stay; an
    /// `after` below them changes nothing. This default, for a store that keeps no dead letters,
    /// does nothing.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be written.
    fn continue_dead_letter_ids(&mut self, after: u64) -> Result<(), StoreError> {
        let _ = after;
        Ok(())
    }
}

/// What a store that keeps no egress cursor answers ([`Store::egress_position`]).
fn no_cursor() -> StoreError {
    StoreError::Backend(
        "this store keeps no egress cursor; an egress needs sqlite or postgres".to_owned(),
    )
}

/// What a store that keeps no delivery cursor answers to a save ([`Store::delivered`]).
fn no_delivery_cursor() -> StoreError {
    StoreError::Backend(
        "this store keeps no delivery cursor; one needs memory, sqlite or postgres".to_owned(),
    )
}

/// A read-only handle on what a store committed, read from any thread beside the store's one
/// writer ([`Store::reading`]).
///
/// Each read answers the store as it stood once some write had landed, never part of one: a
/// write of several instances ([`Store::commit_all`]) is seen whole or not at all. A read never
/// waits for a command to finish, and the writer never waits for a read beyond the moment it
/// takes to hand it the store's current state.
pub trait Reading: Send + Sync {
    /// Every instance of `entity`, as [`Store::scan`] answers them.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn scan(&self, entity: &str) -> Result<Scan, StoreError>;

    /// How many instances each of `entities` holds, as [`Store::counts`] answers them; this
    /// default scans each entity in turn.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn counts(&self, entities: &[String]) -> Result<BTreeMap<String, usize>, StoreError> {
        entities
            .iter()
            .map(|entity| Ok((entity.clone(), self.scan(entity)?.rows.len())))
            .collect()
    }

    /// The events committed after `position`, up to `limit`, as [`Store::events_after`] answers
    /// them.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or, this default, does not read back
    /// the events it commits.
    fn events_after(&self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        let _ = (position, limit);
        Err(no_events())
    }

    /// The events [`Reading::events_after`] answers, each with its own position in the store's
    /// log, at most its write's position ([`Committed::position`]): what an egress posts as the
    /// event's position. The SQLite and PostgreSQL stores answer each event's own feed position,
    /// rising strictly from one event to the next, within a write too. This default, for a store
    /// whose events have no position of their own, answers each at its write's, so the events of
    /// one write share it.
    ///
    /// # Errors
    /// As [`Reading::events_after`].
    fn events_placed_after(
        &self,
        position: u64,
        limit: usize,
    ) -> Result<Vec<(u64, Committed)>, StoreError> {
        Ok(self
            .events_after(position, limit)?
            .into_iter()
            .map(|committed| (committed.position, committed))
            .collect())
    }

    /// [`Reading::events_placed_after`], given up once `stop` is set: a read that waits, for its
    /// turn or for the feed to answer the store's own writes (PostgreSQL's withholds a write while
    /// an older transaction is open anywhere on the server), looks at `stop` while it waits and
    /// answers no event once it is set, so the thread that set it, as an egress stopping at exit,
    /// waits at most one such look for it (`story:leader-exits-promptly-on-sigterm`). This
    /// default, for a store whose reads do not wait, answers no event where `stop` is set before
    /// the read, and reads as [`Reading::events_placed_after`] otherwise.
    ///
    /// # Errors
    /// As [`Reading::events_placed_after`].
    fn events_placed_after_unless_stopped(
        &self,
        position: u64,
        limit: usize,
        stop: &AtomicBool,
    ) -> Result<Vec<(u64, Committed)>, StoreError> {
        if stop.load(Ordering::SeqCst) {
            return Ok(Vec::new());
        }
        self.events_placed_after(position, limit)
    }

    /// [`Reading::events_after`], whose waits, for its turn or for the feed to answer the store's
    /// own writes, look at `stop` and are given up once it is set: `None` for a read given up,
    /// which read nothing to answer; its events, `Some`, for a read that did not wait or whose
    /// wait ended first, the flag set by then or not (`story:leader-exits-promptly-on-sigterm`).
    /// This default, for a store whose reads do not wait, always reads.
    ///
    /// # Errors
    /// As [`Reading::events_after`].
    fn events_after_unless_stopped(
        &self,
        position: u64,
        limit: usize,
        stop: &AtomicBool,
    ) -> Result<Option<Vec<Committed>>, StoreError> {
        let _ = stop;
        self.events_after(position, limit).map(Some)
    }

    /// A position at or past every write that committed an event so far, as
    /// [`Store::events_head`] answers it.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or, this default, does not read back
    /// the events it commits.
    fn events_head(&self) -> Result<u64, StoreError> {
        Err(no_events())
    }

    /// [`Reading::events_head`], given up as [`Reading::events_after_unless_stopped`] is: `None`
    /// for a read given up while it waited, the head for one that did not wait or whose wait
    /// ended first. This default, for a store whose reads do not wait, always reads.
    ///
    /// # Errors
    /// As [`Reading::events_head`].
    fn events_head_unless_stopped(&self, stop: &AtomicBool) -> Result<Option<u64>, StoreError> {
        let _ = stop;
        self.events_head().map(Some)
    }

    /// The id of the log of events the store keeps, as [`Store::events_id`] answers it; `0`
    /// where it names none, as this default does.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn events_id(&self) -> Result<u64, StoreError> {
        Ok(0)
    }

    /// One position of the store for reads of `entities` together ([`Position`]): a scan of
    /// one of them and loads of instances of the others, by identity, answer the store as one
    /// write left it, so a group of writes is seen whole by all of them or by none.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn at(&self, entities: &[String]) -> Result<Box<dyn Position + '_>, StoreError>;
}

/// One position of a store, taken through its reading handle for some of its entities
/// ([`Reading::at`]). The memory and SQLite stores take every entity named as one write left it,
/// at once, and each read of the position answers that. A store that cannot take its entities at
/// once (PostgreSQL) reads each as it stands when first read, and answers by [`Position::holds`]
/// whether none of them moved since: a caller reads again from a new position where one did.
pub trait Position {
    /// Every instance of `entity`, as [`Store::scan`] answers them at this position.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or `entity` is not one the position
    /// was taken for.
    fn scan(&self, entity: &str) -> Result<Scan, StoreError>;

    /// The instance of `entity` with this identity at this position, if one rests, as
    /// [`Store::load`] answers it.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read, or `entity` is not one the position
    /// was taken for.
    fn load(&self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError>;

    /// Whether every read of this position answered the store as one write left it: always for
    /// a position taken at once; for one that is not, whether no write of an entity it read
    /// landed since it first read that entity.
    ///
    /// # Errors
    /// [`StoreError::Backend`] when the store cannot be read.
    fn holds(&self) -> Result<bool, StoreError> {
        Ok(true)
    }
}

/// The refusal of a read of `entity` from a position not taken for it.
pub(crate) fn not_taken(entity: &str) -> StoreError {
    StoreError::Backend(format!(
        "{entity} is not one of the entities this position was taken for"
    ))
}

/// [`Store::commit_all`] on a store that writes one instance at a time: every write's version
/// checked first, then each written in turn, and those written undone where a later one is
/// refused. Each scanned entity is checked before anything is written; the writes then land
/// without the condition, so one write of the entity does not refuse a later one.
fn one_at_a_time<S: Store + ?Sized>(store: &mut S, writes: &[Write]) -> Result<(), StoreError> {
    for scanned in writes.iter().flat_map(Write::scanned) {
        let actual = store.scan(&scanned.entity)?.version;
        if actual != scanned.version {
            return Err(moved(scanned, actual));
        }
    }
    let unconditioned: Vec<Write> = writes
        .iter()
        .map(|write| match write {
            Write::Commit(change) if !change.scanned.is_empty() => Write::Commit(Change {
                scanned: Vec::new(),
                ..change.clone()
            }),
            Write::Remove(removal) if !removal.scanned.is_empty() => Write::Remove(Removal {
                scanned: Vec::new(),
                ..removal.clone()
            }),
            other => other.clone(),
        })
        .collect();
    let writes = unconditioned.as_slice();
    for write in first_writes(writes) {
        let (entity, identity) = write.instance();
        let actual = store.load(entity, identity)?.map(|stored| stored.version);
        if actual != write.expected() {
            return Err(StoreError::Conflict {
                entity: entity.to_owned(),
                identity: identity.to_string(),
                expected: write.expected(),
                actual,
            });
        }
    }
    let mut written: Vec<(&str, &Value, Option<Row>)> = Vec::with_capacity(writes.len());
    for write in writes {
        let (entity, identity) = write.instance();
        let before = store.load(entity, identity)?.map(|stored| stored.row);
        let landed = match write {
            Write::Commit(change) => store.commit(change),
            Write::Remove(removal) => store.remove(removal),
        };
        if let Err(error) = landed {
            for (entity, identity, before) in written.into_iter().rev() {
                // Best effort: the refusal is what the caller is answered, whatever this finds.
                let _ = restore(store, entity, identity, before);
            }
            return Err(error);
        }
        written.push((entity, identity, before));
    }
    Ok(())
}

/// The first write of each instance in `writes`, in order: those whose named version is the one
/// the store holds before any of them lands.
pub(crate) fn first_writes(writes: &[Write]) -> Vec<&Write> {
    let mut seen = std::collections::BTreeSet::new();
    writes
        .iter()
        .filter(|write| {
            let (entity, identity) = write.instance();
            seen.insert(key(entity, identity))
        })
        .collect()
}

/// Writes the instance of `entity` under `identity` back to `before`, with no events: the row it
/// held, or, where it held none, no row.
fn restore<S: Store + ?Sized>(
    store: &mut S,
    entity: &str,
    identity: &Value,
    before: Option<Row>,
) -> Result<(), StoreError> {
    let now = store.load(entity, identity)?.map(|stored| stored.version);
    match (before, now) {
        (Some(row), expected) => store.commit(&Change {
            entity: entity.to_owned(),
            identity: identity.clone(),
            expected,
            row,
            events: Vec::new(),
            scanned: Vec::new(),
        }),
        (None, Some(expected)) => store.remove(&Removal {
            entity: entity.to_owned(),
            identity: identity.clone(),
            expected,
            events: Vec::new(),
            scanned: Vec::new(),
        }),
        (None, None) => Ok(()),
    }
}

/// The key an instance is held under: its entity and its identity as canonical JSON text.
fn key(entity: &str, identity: &Value) -> (String, String) {
    (entity.to_owned(), identity.to_string())
}

/// The identity an instance key's canonical JSON text names.
pub(crate) fn identity_from_key(text: &str) -> Result<Value, StoreError> {
    serde_json::from_str(text)
        .map_err(|error| StoreError::Backend(format!("a stored identity {text}: {error}")))
}

/// A store whose every identity a command hands it is written in one spelling first
/// ([`crate::typed::spelled`]): what [`Store::load`], [`Store::commit`], [`Store::remove`] and
/// [`Store::commit_all`] are given. Every other method is handed on as it is, so the store it
/// wraps answers as it would; what it reads back it keyed in that spelling already.
pub(crate) struct Spelled<'a>(pub(crate) &'a mut dyn Store);

impl Spelled<'_> {
    /// `change` with its identity in the one spelling; borrowed where it is so already.
    fn change(change: &Change) -> Cow<'_, Change> {
        match crate::typed::spelled(&change.identity) {
            Cow::Borrowed(_) => Cow::Borrowed(change),
            Cow::Owned(identity) => Cow::Owned(Change {
                identity,
                ..change.clone()
            }),
        }
    }

    /// `removal` with its identity in the one spelling; borrowed where it is so already.
    fn removal(removal: &Removal) -> Cow<'_, Removal> {
        match crate::typed::spelled(&removal.identity) {
            Cow::Borrowed(_) => Cow::Borrowed(removal),
            Cow::Owned(identity) => Cow::Owned(Removal {
                identity,
                ..removal.clone()
            }),
        }
    }
}

impl Store for Spelled<'_> {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.0.load(entity, &crate::typed::spelled(identity))
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.0.commit(&Self::change(change))
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.0.remove(&Self::removal(removal))
    }

    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        let spelled =
            |write: &Write| matches!(crate::typed::spelled(write.instance().1), Cow::Borrowed(_));
        if writes.iter().all(spelled) {
            return self.0.commit_all(writes);
        }
        let writes = writes
            .iter()
            .map(|write| match write {
                Write::Commit(change) => Write::Commit(Self::change(change).into_owned()),
                Write::Remove(removal) => Write::Remove(Self::removal(removal).into_owned()),
            })
            .collect::<Vec<_>>();
        self.0.commit_all(&writes)
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        self.0.scan(entity)
    }

    fn counts(&mut self, entities: &[String]) -> Result<BTreeMap<String, usize>, StoreError> {
        self.0.counts(entities)
    }

    fn reading(&mut self) -> Option<Arc<dyn Reading>> {
        self.0.reading()
    }

    fn attribute(&mut self, origin: Option<Origin>) {
        self.0.attribute(origin);
    }

    fn outcome(&mut self, outcome: &str) {
        self.0.outcome(outcome);
    }

    fn commit_events(&mut self, events: &[Event], scanned: &[Scanned]) -> Result<(), StoreError> {
        self.0.commit_events(events, scanned)
    }

    fn forget_events(&mut self) -> Result<(), StoreError> {
        self.0.forget_events()
    }

    fn events_after(&mut self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        self.0.events_after(position, limit)
    }

    fn events_head(&mut self) -> Result<u64, StoreError> {
        self.0.events_head()
    }

    fn egress_position(&mut self, call: &str) -> Result<u64, StoreError> {
        self.0.egress_position(call)
    }

    fn egress_posted(&mut self, call: &str, position: u64) -> Result<(), StoreError> {
        self.0.egress_posted(call, position)
    }

    fn delivery_position(&mut self) -> Result<Option<u64>, StoreError> {
        self.0.delivery_position()
    }

    fn delivered(&mut self, position: u64) -> Result<(), StoreError> {
        self.0.delivered(position)
    }
}

/// Instances held only while the process runs: `store.ephemeral`, or `store.durable` bound to
/// `memory` in an environment that accepts losing state on restart.
///
/// Its rows are shared with its reading handles ([`Store::reading`]), each entity's as its own
/// value: a write changes them under a lock held only while the write lands, and a read takes
/// them as they stand and reads them without the lock. Where a read still holds an entity a write
/// changes, the write changes a copy of that entity alone, so neither waits for the other and a
/// write never copies an entity it does not change. The events it committed are shared alike, in
/// chunks ([`Events`]), so a read of them never makes a write copy more than one chunk.
#[derive(Debug, Default)]
pub struct MemoryStore {
    held: Arc<RwLock<Held>>,
    /// The command the writes are attributed to ([`Store::attribute`]).
    origin: Option<Origin>,
    /// The outcome named for the writes ([`Store::outcome`]).
    outcome: Option<String>,
}

/// What a [`MemoryStore`] holds: each entity's instances, by qualified name, each as one value its
/// reads share, and every event committed.
#[derive(Debug, Default)]
struct Held {
    entities: BTreeMap<String, Arc<Instances>>,
    events: Events,
    /// The id of its log of events ([`Store::events_id`]).
    log: LogId,
    /// The dead letters it keeps ([`Store::keep_dead_letter`]), by id.
    letters: BTreeMap<u64, DeadLetter>,
    /// The id of the last dead letter it kept, `0` before the first.
    lettered: u64,
    /// Its delivery cursor ([`Store::delivery_position`]), `None` before the first save.
    delivery: Option<u64>,
}

/// The id of a [`MemoryStore`]'s log of events: random, never `0`, drawn when the store is made.
#[derive(Debug, Clone, Copy)]
struct LogId(u64);

impl Default for LogId {
    fn default() -> Self {
        Self(uuid::Uuid::new_v4().as_u64_pair().0.max(1))
    }
}

/// How many events one chunk of [`Events`] holds before it is sealed.
const CHUNK: usize = 256;

/// Every event a [`MemoryStore`] committed, in commit order, as chunks its reads share. A sealed
/// chunk never changes again; only the open one grows, and where a read still holds it, the event
/// lands on a copy of it alone. So a read takes the chunks as they stand under the store's lock,
/// one pointer each, and reads them without it.
#[derive(Debug, Default)]
struct Events {
    sealed: Vec<Arc<Vec<Committed>>>,
    open: Arc<Vec<Committed>>,
    /// The position of the last write that committed an event.
    position: u64,
}

impl Events {
    /// Records `events`, which one write of `instances` committed, at the next position,
    /// attributed to `origin` and `outcome`.
    fn record(
        &mut self,
        events: Vec<Event>,
        origin: Option<&Origin>,
        outcome: Option<&String>,
        instances: &[(String, Value)],
    ) {
        if events.is_empty() {
            return;
        }
        self.position += 1;
        for event in events {
            if self.open.len() >= CHUNK {
                let full = std::mem::take(&mut self.open);
                self.sealed.push(full);
            }
            Arc::make_mut(&mut self.open).push(Committed {
                position: self.position,
                origin: origin.cloned(),
                outcome: outcome.cloned(),
                instances: instances.to_vec(),
                event,
            });
        }
    }

    fn chunks(&self) -> Vec<Arc<Vec<Committed>>> {
        self.sealed
            .iter()
            .chain(std::iter::once(&self.open))
            .cloned()
            .collect()
    }
}

/// The first events of `committed`, events in commit order, write by write up to the write that
/// brings them to `limit`, which is taken whole: what [`Store::events_after`] answers out of
/// every event after its position. None for a limit of 0; all of them where they are fewer than
/// `limit`.
pub fn whole_writes<'a>(
    committed: impl IntoIterator<Item = &'a Committed>,
    limit: usize,
) -> Vec<Committed> {
    let mut taken: Vec<Committed> = Vec::new();
    for committed in committed {
        let same_write = taken
            .last()
            .is_some_and(|last| last.position == committed.position);
        if taken.len() >= limit && !same_write {
            break;
        }
        taken.push(committed.clone());
    }
    taken
}

/// The position of the last write `held` recorded events of, kept past a reset that forgot
/// them ([`Store::events_head`]).
fn events_head(held: &RwLock<Held>) -> u64 {
    held.read()
        .unwrap_or_else(PoisonError::into_inner)
        .events
        .position
}

/// The events `held` holds past `position`, up to `limit` ([`whole_writes`]): its chunks taken
/// under its lock, read without it.
fn committed_after(held: &RwLock<Held>, position: u64, limit: usize) -> Vec<Committed> {
    let chunks = held
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .events
        .chunks();
    whole_writes(
        chunks
            .iter()
            .filter(|chunk| chunk.last().is_some_and(|last| last.position > position))
            .flat_map(|chunk| chunk.iter())
            .filter(|committed| committed.position > position),
        limit,
    )
}

/// The instances of one entity in a [`MemoryStore`].
#[derive(Debug, Default, Clone)]
struct Instances {
    /// Each instance's row, by its identity as canonical JSON text.
    rows: BTreeMap<String, Stored>,
    /// The last version of each removed instance, so one created again under its identity goes
    /// on from it and no commit that read the removed row matches the new one.
    removed: BTreeMap<String, u64>,
    /// How many writes of its instances landed.
    version: u64,
}

/// What one instance held before a group of writes touched it: its row and its last removed
/// version.
type Before = (Option<Stored>, Option<u64>);

impl Held {
    fn version(&self, entity: &str) -> u64 {
        self.entities
            .get(entity)
            .map_or(0, |instances| instances.version)
    }

    /// The instances of `entity`, to change: copied first where a read still holds them.
    fn changing(&mut self, entity: &str) -> &mut Instances {
        if !self.entities.contains_key(entity) {
            self.entities.insert(entity.to_owned(), Arc::default());
        }
        Arc::make_mut(
            self.entities
                .get_mut(entity)
                .expect("the entity was inserted"),
        )
    }

    /// Refuses a write conditioned on an entity that moved since it was scanned.
    fn unmoved(&self, scanned: &[Scanned]) -> Result<(), StoreError> {
        for scanned in scanned {
            let actual = self.version(&scanned.entity);
            if actual != scanned.version {
                return Err(moved(scanned, actual));
            }
        }
        Ok(())
    }

    /// Writes `change`, checking only the version of its instance; its events are recorded on
    /// `events`.
    fn put(&mut self, change: &Change, events: &mut Vec<Event>) -> Result<(), StoreError> {
        let identity = change.identity.to_string();
        let actual = self
            .entities
            .get(&change.entity)
            .and_then(|instances| instances.rows.get(&identity))
            .map(|stored| stored.version);
        if actual != change.expected {
            return Err(StoreError::Conflict {
                entity: change.entity.clone(),
                identity,
                expected: change.expected,
                actual,
            });
        }
        let instances = self.changing(&change.entity);
        let version = actual
            .or_else(|| instances.removed.get(&identity).copied())
            .unwrap_or(0)
            + 1;
        instances.rows.insert(
            identity,
            Stored {
                row: change.row.clone(),
                version,
            },
        );
        instances.version += 1;
        events.extend(change.events.iter().cloned());
        Ok(())
    }

    /// Removes the instance `removal` names; its events are recorded on `events`.
    fn remove(&mut self, removal: &Removal, events: &mut Vec<Event>) -> Result<(), StoreError> {
        let identity = removal.identity.to_string();
        let actual = self
            .entities
            .get(&removal.entity)
            .and_then(|instances| instances.rows.get(&identity))
            .map(|stored| stored.version);
        if actual != Some(removal.expected) {
            return Err(StoreError::Conflict {
                entity: removal.entity.clone(),
                identity,
                expected: Some(removal.expected),
                actual,
            });
        }
        let instances = self.changing(&removal.entity);
        instances.rows.remove(&identity);
        instances.removed.insert(identity, removal.expected);
        instances.version += 1;
        events.extend(removal.events.iter().cloned());
        Ok(())
    }

    /// Checks every write's scanned entities, then writes each in turn, keeping what each
    /// instance it touches held before and each entity's version; where one is refused, every
    /// instance and version is put back and the events recorded since dropped.
    fn commit_all(&mut self, writes: &[Write], events: &mut Vec<Event>) -> Result<(), StoreError> {
        for write in writes {
            self.unmoved(write.scanned())?;
        }
        let mut before: BTreeMap<(String, String), Before> = BTreeMap::new();
        let mut versions: BTreeMap<String, u64> = BTreeMap::new();
        let recorded = events.len();
        for write in writes {
            let (entity, identity) = write.instance();
            let key = key(entity, identity);
            if !versions.contains_key(entity) {
                versions.insert(entity.to_owned(), self.version(entity));
            }
            if let std::collections::btree_map::Entry::Vacant(vacant) = before.entry(key) {
                let instances = self.entities.get(entity);
                let held = (
                    instances.and_then(|instances| instances.rows.get(&vacant.key().1).cloned()),
                    instances.and_then(|instances| instances.removed.get(&vacant.key().1).copied()),
                );
                vacant.insert(held);
            }
            let landed = match write {
                Write::Commit(change) => self.put(change, events),
                Write::Remove(removal) => self.remove(removal, events),
            };
            if let Err(error) = landed {
                for ((entity, identity), (row, removed)) in before {
                    let instances = self.changing(&entity);
                    match row {
                        Some(row) => instances.rows.insert(identity.clone(), row),
                        None => instances.rows.remove(&identity),
                    };
                    match removed {
                        Some(version) => instances.removed.insert(identity, version),
                        None => instances.removed.remove(&identity),
                    };
                }
                for (entity, version) in versions {
                    self.changing(&entity).version = version;
                }
                events.truncate(recorded);
                return Err(error);
            }
        }
        Ok(())
    }

    fn load(&self, entity: &str, identity: &Value) -> Option<Stored> {
        self.entities
            .get(entity)?
            .rows
            .get(&identity.to_string())
            .cloned()
    }
}

impl Instances {
    fn scan(&self) -> Result<Scan, StoreError> {
        let rows = self
            .rows
            .iter()
            .map(|(identity, stored)| Ok((identity_from_key(identity)?, stored.clone())))
            .collect::<Result<_, StoreError>>()?;
        Ok(Scan {
            rows,
            version: self.version,
        })
    }
}

/// What `held` holds of `entity` now: taken under its lock, read without it. Only the entity is
/// taken, so a write of any other entity changes it in place.
fn standing(held: &RwLock<Held>, entity: &str) -> Option<Arc<Instances>> {
    held.read()
        .unwrap_or_else(PoisonError::into_inner)
        .entities
        .get(entity)
        .cloned()
}

/// Every instance of `entity` in `held`, as it stands.
fn scanned(held: &RwLock<Held>, entity: &str) -> Result<Scan, StoreError> {
    standing(held, entity).map_or_else(|| Ok(Scan::default()), |instances| instances.scan())
}

impl MemoryStore {
    /// Every event committed so far, in commit order.
    pub fn events(&self) -> Vec<Event> {
        committed_after(&self.held, 0, usize::MAX)
            .into_iter()
            .map(|committed| committed.event)
            .collect()
    }

    /// Lands one write on what the store holds, under its lock: on each entity it changes
    /// itself where no read holds it, else on a copy of that entity that then stands in its place.
    /// The events it committed are recorded with it, under the same lock, so a read sees the
    /// write and its events together, with the instances it writes (`instances`, as
    /// [`instances_of`] lists them).
    fn write(
        &mut self,
        instances: &[(String, Value)],
        write: impl FnOnce(&mut Held, &mut Vec<Event>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        let mut events = Vec::new();
        write(&mut held, &mut events)?;
        held.events.record(
            events,
            self.origin.as_ref(),
            self.outcome.as_ref(),
            instances,
        );
        Ok(())
    }
}

impl Store for MemoryStore {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        Ok(self
            .held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .load(entity, identity))
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        let instances = [(change.entity.clone(), change.identity.clone())];
        self.write(&instances, |held, events| {
            held.unmoved(&change.scanned)?;
            held.put(change, events)
        })
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        let instances = [(removal.entity.clone(), removal.identity.clone())];
        self.write(&instances, |held, events| {
            held.unmoved(&removal.scanned)?;
            held.remove(removal, events)
        })
    }

    /// Checks every write's scanned entities, then writes each in turn, keeping what each
    /// instance it touches held before; where one is refused, every instance is put back and the
    /// events recorded since dropped. A read sees all of them or none.
    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        self.write(&instances_of(writes), |held, events| {
            held.commit_all(writes, events)
        })
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        scanned(&self.held, entity)
    }

    fn reading(&mut self) -> Option<Arc<dyn Reading>> {
        Some(Arc::new(MemoryReading(Arc::clone(&self.held))))
    }

    /// Names no outcome until one is named again.
    fn attribute(&mut self, origin: Option<Origin>) {
        self.origin = origin;
        self.outcome = None;
    }

    fn outcome(&mut self, outcome: &str) {
        self.outcome = Some(outcome.to_owned());
    }

    fn commit_events(&mut self, events: &[Event], scanned: &[Scanned]) -> Result<(), StoreError> {
        if events.is_empty() {
            return Ok(());
        }
        self.write(&[], |held, recorded| {
            held.unmoved(scanned)?;
            recorded.extend(events.iter().cloned());
            Ok(())
        })
    }

    /// Drops every event held, and every dead letter; a read still holding their chunks reads
    /// them still.
    fn forget_events(&mut self) -> Result<(), StoreError> {
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        held.events = Events {
            position: held.events.position,
            ..Events::default()
        };
        held.letters.clear();
        Ok(())
    }

    fn keep_dead_letter(&mut self, letter: &DeadLetter) -> Result<u64, StoreError> {
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        held.lettered += 1;
        let id = held.lettered;
        held.letters.insert(id, letter.clone());
        Ok(id)
    }

    fn dead_letters(&mut self) -> Result<Vec<(u64, DeadLetter)>, StoreError> {
        let held = self.held.read().unwrap_or_else(PoisonError::into_inner);
        Ok(held
            .letters
            .iter()
            .map(|(id, letter)| (*id, letter.clone()))
            .collect())
    }

    fn take_dead_letter(&mut self, id: u64) -> Result<Option<DeadLetter>, StoreError> {
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        Ok(held.letters.remove(&id))
    }

    fn last_dead_letter_id(&mut self) -> Result<u64, StoreError> {
        Ok(self
            .held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .lettered)
    }

    fn continue_dead_letter_ids(&mut self, after: u64) -> Result<(), StoreError> {
        let mut held = self.held.write().unwrap_or_else(PoisonError::into_inner);
        held.lettered = held.lettered.max(after);
        Ok(())
    }

    /// Kept in memory, lost with the store.
    fn delivery_position(&mut self) -> Result<Option<u64>, StoreError> {
        Ok(self
            .held
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .delivery)
    }

    fn delivered(&mut self, position: u64) -> Result<(), StoreError> {
        self.held
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .delivery = Some(position);
        Ok(())
    }

    fn events_after(&mut self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        Ok(committed_after(&self.held, position, limit))
    }

    fn events_head(&mut self) -> Result<u64, StoreError> {
        Ok(events_head(&self.held))
    }

    /// Drawn at random when the store was made, and kept past a reset that forgot its events,
    /// whose positions go on.
    fn events_id(&mut self) -> Result<u64, StoreError> {
        Ok(events_id(&self.held))
    }
}

/// The id of the log of events `held` keeps ([`Store::events_id`]).
fn events_id(held: &RwLock<Held>) -> u64 {
    held.read().unwrap_or_else(PoisonError::into_inner).log.0
}

/// The reading handle of a [`MemoryStore`]: what it holds, read as it stands.
struct MemoryReading(Arc<RwLock<Held>>);

impl Reading for MemoryReading {
    fn scan(&self, entity: &str) -> Result<Scan, StoreError> {
        scanned(&self.0, entity)
    }

    fn events_after(&self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        Ok(committed_after(&self.0, position, limit))
    }

    fn events_head(&self) -> Result<u64, StoreError> {
        Ok(events_head(&self.0))
    }

    fn events_id(&self) -> Result<u64, StoreError> {
        Ok(events_id(&self.0))
    }

    /// Every entity's count as one write left them all: taken under one lock.
    fn counts(&self, entities: &[String]) -> Result<BTreeMap<String, usize>, StoreError> {
        let held = self.0.read().unwrap_or_else(PoisonError::into_inner);
        Ok(entities
            .iter()
            .map(|entity| {
                let rows = held
                    .entities
                    .get(entity)
                    .map_or(0, |instances| instances.rows.len());
                (entity.clone(), rows)
            })
            .collect())
    }

    /// Each entity as it stands, taken under one lock: a write of one of them lands on a copy
    /// of that entity alone while the position holds it.
    fn at(&self, entities: &[String]) -> Result<Box<dyn Position + '_>, StoreError> {
        let held = self.0.read().unwrap_or_else(PoisonError::into_inner);
        Ok(Box::new(MemoryPosition(
            entities
                .iter()
                .map(|entity| (entity.clone(), held.entities.get(entity).cloned()))
                .collect(),
        )))
    }
}

/// A position of a [`MemoryStore`]: each entity taken, as it stood, `None` for one holding
/// nothing yet.
struct MemoryPosition(BTreeMap<String, Option<Arc<Instances>>>);

impl Position for MemoryPosition {
    fn scan(&self, entity: &str) -> Result<Scan, StoreError> {
        match self.0.get(entity) {
            Some(Some(instances)) => instances.scan(),
            Some(None) => Ok(Scan::default()),
            None => Err(not_taken(entity)),
        }
    }

    fn load(&self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        match self.0.get(entity) {
            Some(Some(instances)) => Ok(instances.rows.get(&identity.to_string()).cloned()),
            Some(None) => Ok(None),
            None => Err(not_taken(entity)),
        }
    }
}
