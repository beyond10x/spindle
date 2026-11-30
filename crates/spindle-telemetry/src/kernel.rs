//! Recording around the kernel: what `execute` answered, and what the store committed and how
//! long it took.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use spindle_kernel::{
    Change, ExecuteError, Executed, Reading, Removal, Store, StoreError, Stored, Write,
};

use crate::port::{Failure, Instant, Outcome, Record, Sink, StoreOp};

impl From<&ExecuteError> for Failure {
    fn from(error: &ExecuteError) -> Self {
        match error {
            ExecuteError::UnknownCommand(_) => Self::UnknownCommand,
            ExecuteError::Unsupported { .. } => Self::Unsupported,
            ExecuteError::InvalidInput(_) => Self::InvalidInput,
            ExecuteError::Undecidable { .. } => Self::Undecidable,
            ExecuteError::Undecided { .. } => Self::Undecided,
            ExecuteError::NoValue { .. } => Self::NoValue,
            ExecuteError::InvalidValue(_) => Self::InvalidValue,
            ExecuteError::BrokenInvariant { .. } => Self::BrokenInvariant,
            ExecuteError::Undeclared { .. } => Self::Undeclared,
            ExecuteError::Store(_) => Self::Store,
            ExecuteError::NotGranted { .. } => Self::NotGranted,
        }
    }
}

impl Sink {
    /// Records what `spindle_kernel::execute` answered for `command`, and how long it took.
    pub fn executed(
        &self,
        command: &str,
        result: &Result<Executed, ExecuteError>,
        elapsed: Duration,
    ) {
        let outcome = match result {
            Ok(executed) => Outcome::Declared(&executed.outcome),
            Err(error) => Outcome::Failed(Failure::from(error)),
        };
        self.record(Record::Command {
            command,
            outcome,
            elapsed,
        });
    }
}

/// A [`Store`] that records every change it commits: `store.rows_written`,
/// `store.bytes_written` and `event.<Event>.appended`; and times each load and scan, and each
/// write it lands, as a [`Record::Stored`] (two `Instant::now()` calls, one lookup and no
/// allocation per call). A count (`Store::counts`), a refused write and a write of nothing land
/// no sample but are store time all the same, a [`Record::StoreTime`]; the event and dead-letter
/// reads are not timed.
///
/// Bytes are the length of the JSON encoding of the row and of each event, the same for every
/// backend; they are counted into a writer that keeps no bytes.
#[derive(Debug)]
pub struct CountingStore<S> {
    inner: S,
    sink: Sink,
}

impl<S: Store> CountingStore<S> {
    /// Counts what `inner` commits into `sink`.
    pub fn new(inner: S, sink: Sink) -> Self {
        Self { inner, sink }
    }

    /// The wrapped store.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    /// The wrapped store, mutably.
    pub fn inner_mut(&mut self) -> &mut S {
        &mut self.inner
    }
}

impl<S: Store> Store for CountingStore<S> {
    /// Timed, answered or not: a [`Record::Stored`] of [`StoreOp::Read`].
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        let started = Instant::now();
        let loaded = self.inner.load(entity, identity);
        self.timed(entity, StoreOp::Read, started, started.elapsed());
        loaded
    }

    /// Timed, answered or not: a [`Record::Stored`] of [`StoreOp::Read`].
    fn scan(&mut self, entity: &str) -> Result<spindle_kernel::Scan, StoreError> {
        let started = Instant::now();
        let scanned = self.inner.scan(entity);
        self.timed(entity, StoreOp::Read, started, started.elapsed());
        scanned
    }

    /// No sample, but store time: a [`Record::StoreTime`].
    fn counts(
        &mut self,
        entities: &[String],
    ) -> Result<std::collections::BTreeMap<String, usize>, StoreError> {
        let started = Instant::now();
        let counted = self.inner.counts(entities);
        self.untimed(started);
        counted
    }

    /// Timed once it lands: a [`Record::Stored`] of [`StoreOp::Append`]; refused, a
    /// [`Record::StoreTime`].
    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        let started = Instant::now();
        if let Err(error) = self.inner.commit(change) {
            self.untimed(started);
            return Err(error);
        }
        self.timed(&change.entity, StoreOp::Append, started, started.elapsed());
        self.committed(change);
        Ok(())
    }

    /// The writes land in `inner` together, then count as each would alone; each is timed with
    /// an equal share of the call's time. Refused, or with no write, the call is a
    /// [`Record::StoreTime`].
    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        let started = Instant::now();
        let landed = self.inner.commit_all(writes);
        if landed.is_err() || writes.is_empty() {
            self.untimed(started);
            return landed;
        }
        let share = shared(started.elapsed(), writes.len());
        for write in writes {
            match write {
                Write::Commit(change) => {
                    self.timed(&change.entity, StoreOp::Append, started, share);
                    self.committed(change);
                }
                Write::Remove(removal) => {
                    self.timed(&removal.entity, StoreOp::Append, started, share);
                    self.removed(removal);
                }
            }
        }
        Ok(())
    }

    /// Timed once it lands: a [`Record::Stored`] of [`StoreOp::Append`]; refused, a
    /// [`Record::StoreTime`].
    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        let started = Instant::now();
        if let Err(error) = self.inner.remove(removal) {
            self.untimed(started);
            return Err(error);
        }
        self.timed(&removal.entity, StoreOp::Append, started, started.elapsed());
        self.removed(removal);
        Ok(())
    }

    /// Reads are not counted nor timed, so the handle is the inner store's own.
    fn reading(&mut self) -> Option<Arc<dyn Reading>> {
        self.inner.reading()
    }

    fn attribute(&mut self, origin: Option<spindle_kernel::Origin>) {
        self.inner.attribute(origin);
    }

    fn outcome(&mut self, outcome: &str) {
        self.inner.outcome(outcome);
    }

    /// Not counted: an event no write of a row carries counts nothing appended. Timed once it
    /// lands: a [`Record::Stored`] of [`StoreOp::AppendEvent`] per event, each with an equal
    /// share of the call's time. Refused, or with no event, the call is a [`Record::StoreTime`].
    fn commit_events(
        &mut self,
        events: &[spindle_kernel::Event],
        scanned: &[spindle_kernel::Scanned],
    ) -> Result<(), StoreError> {
        let started = Instant::now();
        let landed = self.inner.commit_events(events, scanned);
        if landed.is_err() || events.is_empty() {
            self.untimed(started);
            return landed;
        }
        let share = shared(started.elapsed(), events.len());
        for event in events {
            self.timed(&event.name, StoreOp::AppendEvent, started, share);
        }
        Ok(())
    }

    fn forget_events(&mut self) -> Result<(), StoreError> {
        self.inner.forget_events()
    }

    fn events_after(
        &mut self,
        position: u64,
        limit: usize,
    ) -> Result<Vec<spindle_kernel::Committed>, StoreError> {
        self.inner.events_after(position, limit)
    }

    fn events_head(&mut self) -> Result<u64, StoreError> {
        self.inner.events_head()
    }

    fn events_id(&mut self) -> Result<u64, StoreError> {
        self.inner.events_id()
    }

    fn keep_dead_letter(&mut self, letter: &spindle_kernel::DeadLetter) -> Result<u64, StoreError> {
        self.inner.keep_dead_letter(letter)
    }

    fn dead_letters(&mut self) -> Result<Vec<(u64, spindle_kernel::DeadLetter)>, StoreError> {
        self.inner.dead_letters()
    }

    fn take_dead_letter(
        &mut self,
        id: u64,
    ) -> Result<Option<spindle_kernel::DeadLetter>, StoreError> {
        self.inner.take_dead_letter(id)
    }

    fn last_dead_letter_id(&mut self) -> Result<u64, StoreError> {
        self.inner.last_dead_letter_id()
    }

    fn continue_dead_letter_ids(&mut self, after: u64) -> Result<(), StoreError> {
        self.inner.continue_dead_letter_ids(after)
    }

    fn delivery_position(&mut self) -> Result<Option<u64>, StoreError> {
        self.inner.delivery_position()
    }

    fn delivered(&mut self, position: u64) -> Result<(), StoreError> {
        self.inner.delivered(position)
    }
}

/// `elapsed` shared equally between `parts`; all of it for one or none.
fn shared(elapsed: Duration, parts: usize) -> Duration {
    match u32::try_from(parts) {
        Ok(0 | 1) => elapsed,
        Ok(parts) => elapsed / parts,
        Err(_) => elapsed / u32::MAX,
    }
}

impl<S: Store> CountingStore<S> {
    /// Records that the store spent `elapsed` from `started` on `op` of `name`.
    fn timed(&self, name: &str, op: StoreOp, started: Instant, elapsed: Duration) {
        self.sink.record(Record::Stored {
            name,
            op,
            started,
            elapsed,
        });
    }

    /// Records that the store spent the time since `started` on a call that lands no sample.
    fn untimed(&self, started: Instant) {
        self.sink.record(Record::StoreTime {
            started,
            elapsed: started.elapsed(),
        });
    }

    /// Counts `change`, which `inner` committed.
    fn committed(&self, change: &Change) {
        let mut length = Length::default();
        let encoded = serde_json::to_writer(&mut length, &change.row).is_ok()
            && change
                .events
                .iter()
                .all(|event| serde_json::to_writer(&mut length, event).is_ok());
        if encoded {
            self.sink.record(Record::Written {
                rows: 1,
                bytes: length.0,
            });
        }
        for event in &change.events {
            self.sink.record(Record::Appended { event: &event.name });
        }
    }

    /// Counts `removal`, which `inner` committed: one row written, its bytes those of its
    /// events, since no row rests.
    fn removed(&self, removal: &Removal) {
        let mut length = Length::default();
        let encoded = removal
            .events
            .iter()
            .all(|event| serde_json::to_writer(&mut length, event).is_ok());
        if encoded {
            self.sink.record(Record::Written {
                rows: 1,
                bytes: length.0,
            });
        }
        for event in &removal.events {
            self.sink.record(Record::Appended { event: &event.name });
        }
    }
}

/// A writer that counts the bytes written to it and keeps none.
#[derive(Debug, Default)]
struct Length(u64);

impl io::Write for Length {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len() as u64);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
