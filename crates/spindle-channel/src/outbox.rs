//! Envelopes held until the state that produced them is durable.

use std::time::SystemTime;

use crate::model::Envelope;

/// Envelopes staged against the log position of the state that produced them, each with the
/// civil time it was staged at.
///
/// Nothing is released before its position is marked durable; then it is released in the order
/// staged. The outbox itself is memory: surviving a crash is the producer's log's job, which
/// replays the events of every durable position that was not yet sent.
#[derive(Debug, Default)]
pub struct Outbox {
    staged: Vec<(u64, SystemTime, Envelope)>,
    durable: Option<u64>,
}

impl Outbox {
    /// Holds `envelope`, staged at the civil time `staged_at`, until `position` is durable.
    pub fn stage(&mut self, position: u64, staged_at: SystemTime, envelope: Envelope) {
        self.staged.push((position, staged_at, envelope));
    }

    /// Every position up to and including `through` is durable. Never moves backwards.
    pub fn mark_durable(&mut self, through: u64) {
        self.durable = Some(self.durable.map_or(through, |durable| durable.max(through)));
    }

    /// Takes every envelope whose state is durable, in the order staged, each with the civil
    /// time it was staged at.
    pub fn release(&mut self) -> Vec<(SystemTime, Envelope)> {
        let Some(durable) = self.durable else {
            return Vec::new();
        };
        let (released, held) = std::mem::take(&mut self.staged)
            .into_iter()
            .partition::<Vec<_>, _>(|(position, _, _)| *position <= durable);
        self.staged = held;
        released
            .into_iter()
            .map(|(_, staged_at, envelope)| (staged_at, envelope))
            .collect()
    }

    /// The civil time the oldest envelope held was staged at; `None` when nothing is held.
    pub fn oldest(&self) -> Option<SystemTime> {
        self.staged.iter().map(|(_, staged_at, _)| *staged_at).min()
    }

    /// How many envelopes are held.
    pub fn len(&self) -> usize {
        self.staged.len()
    }

    /// Whether nothing is held.
    pub fn is_empty(&self) -> bool {
        self.staged.is_empty()
    }
}
