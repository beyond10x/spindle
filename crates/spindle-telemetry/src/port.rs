//! The port the runtime records through.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

/// A point in time on the monotonic clock: `std::time::Instant`, or on `wasm32-unknown-unknown`,
/// where the standard library has no clock, `web-time`'s (`performance.now()`), as
/// `spindle_timer::Instant` is.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub use std::time::Instant;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use web_time::Instant;

/// Where the runtime reports what it did.
///
/// Called on the command path, so an implementation must not block and should not allocate: the
/// default, [`Counters`](crate::Counters), increments an atomic per record.
pub trait Telemetry: Send + Sync {
    /// Takes one record.
    fn record(&self, record: Record<'_>);
}

/// One thing the runtime did. Names are the specification's, as the ESS handles display them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record<'a> {
    /// The kernel executed a command, or failed to.
    Command {
        /// The command's qualified name.
        command: &'a str,
        /// What came of it.
        outcome: Outcome<'a>,
        /// How long `execute` took.
        elapsed: Duration,
    },
    /// The store committed an event.
    Appended {
        /// The event's qualified name.
        event: &'a str,
    },
    /// The store committed a change.
    Written {
        /// Rows written.
        rows: u64,
        /// Bytes written: the JSON encoding of the rows and their events.
        bytes: u64,
    },
    /// A channel endpoint carried an envelope of an event binding.
    Carried {
        /// The binding.
        binding: &'a str,
        /// What happened to the envelope.
        carried: Carried,
    },
    /// The receiving component invoked the command of an `on_failure: retry` binding, or gave
    /// up on it.
    Retried {
        /// The binding.
        binding: &'a str,
        /// What happened to the invocation.
        retried: Retried,
    },
    /// The timer did something for a periodic binding.
    Timed {
        /// The binding.
        binding: &'a str,
        /// What it did.
        timed: Timed,
        /// How many times.
        count: u64,
    },
    /// The store answered a load or a scan, or landed a write (`CountingStore`).
    Stored {
        /// The entity read or written, by qualified name; for [`StoreOp::AppendEvent`], the
        /// event appended.
        name: &'a str,
        /// What the store did.
        op: StoreOp,
        /// When the call started.
        started: Instant,
        /// How long it took; a call that landed several writes shares its time between them.
        elapsed: Duration,
    },
    /// The store spent time on a call that lands no [`Record::Stored`]: a write it refused, a
    /// write of nothing, or a count (`Store::counts`). It is store time all the same, which a
    /// decision leaves out ([`Counters::stored`](crate::Counters::stored)).
    StoreTime {
        /// When the call started.
        started: Instant,
        /// How long it took.
        elapsed: Duration,
    },
    /// The kernel decided a command: the host's time around `execute`, less the time the stores
    /// it read and wrote took during the call ([`Sink::decided`]).
    Decided {
        /// The command's qualified name.
        command: &'a str,
        /// When the call started.
        started: Instant,
        /// How long the decision took, the store's time left out.
        elapsed: Duration,
    },
    /// The host read a view it has ([`Sink::viewed`]): one record per read, answered or refused
    /// once the view was found. A read of a view the host does not have records nothing.
    Viewed {
        /// The view's qualified name.
        view: &'a str,
        /// What came of the read.
        read: ViewRead,
        /// The rows an answered read returned: the rows of its page, not its total; 0 for a
        /// refused read.
        rows: u64,
        /// When the read started.
        started: Instant,
        /// How long it took.
        elapsed: Duration,
    },
    /// The receiving component ran the command an envelope of an event binding carried
    /// ([`Sink::delivery`]): timed from the instant its sender put in it.
    Delivered {
        /// The binding.
        binding: &'a str,
        /// When the envelope left its sender's outbox, on the receiver's monotonic clock.
        started: Instant,
        /// From then to its command having run here.
        elapsed: Duration,
    },
    /// The command of a periodic binding's tick started after the tick's deadline
    /// ([`Sink::tick_lag`]).
    TickLag {
        /// The binding.
        binding: &'a str,
        /// The deadline the tick stands for.
        deadline: Instant,
        /// From the deadline to the command starting.
        lag: Duration,
    },
}

/// What came of one read of a view ([`Record::Viewed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViewRead {
    /// The view answered, with rows or with none.
    Answered,
    /// The view was found and the read then failed: a parameter refused, a construct the host
    /// does not read, or a store that could not be read.
    Refused,
}

impl ViewRead {
    /// Every result, in declaration order.
    pub const ALL: [Self; 2] = [Self::Answered, Self::Refused];

    /// Its name in a counter and in the `result` label: `answered` or `refused`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Refused => "refused",
        }
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// What a store did in one [`Record::Stored`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StoreOp {
    /// A load or a scan of an entity.
    Read,
    /// A write of an entity's instance that landed: a commit or a removal, alone or in a group.
    Append,
    /// An event appended by a write without a row (`Store::commit_events`).
    AppendEvent,
}

impl StoreOp {
    /// Every operation, in declaration order.
    pub const ALL: [Self; 3] = [Self::Read, Self::Append, Self::AppendEvent];

    /// Its name in a counter: `read`, or `append` for both writes.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Append | Self::AppendEvent => "append",
        }
    }

    /// What its name names, a `spindle.observe.MetricLabelKind`: `entity`, or `event` for
    /// [`StoreOp::AppendEvent`].
    pub fn kind(self) -> &'static str {
        match self {
            Self::Read | Self::Append => "entity",
            Self::AppendEvent => "event",
        }
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// What came of one command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome<'a> {
    /// The model selected this declared outcome; a refusing outcome is one of these.
    Declared(&'a str),
    /// The command did not execute.
    Failed(Failure),
}

/// Why a command did not execute: the kernel's error kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Failure {
    /// No command of that name.
    UnknownCommand,
    /// A construct the kernel does not run.
    Unsupported,
    /// The input is not what the command declares.
    InvalidInput,
    /// A guard is undecidable.
    Undecidable,
    /// The decider gave no answer.
    Undecided,
    /// A determined value could not be computed.
    NoValue,
    /// A written value is not of its declared type.
    InvalidValue,
    /// An entity invariant would break.
    BrokenInvariant,
    /// The model declares no outcome for the request.
    Undeclared,
    /// The store could not read or commit; where it cannot say whether the commit landed
    /// (`spindle_kernel::StoreError::Unknown`), the command's effect may have been written.
    Store,
    /// The actor it was sent as holds no grant for it.
    NotGranted,
}

impl Failure {
    /// Every failure, in declaration order.
    pub const ALL: [Self; 11] = [
        Self::UnknownCommand,
        Self::Unsupported,
        Self::InvalidInput,
        Self::Undecidable,
        Self::Undecided,
        Self::NoValue,
        Self::InvalidValue,
        Self::BrokenInvariant,
        Self::Undeclared,
        Self::Store,
        Self::NotGranted,
    ];

    /// The kernel's name for it, as `ExecuteError::kind` gives it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownCommand => "unknown_command",
            Self::Unsupported => "unsupported",
            Self::InvalidInput => "invalid_input",
            Self::Undecidable => "undecidable",
            Self::Undecided => "undecided",
            Self::NoValue => "no_value",
            Self::InvalidValue => "invalid_value",
            Self::BrokenInvariant => "broken_invariant",
            Self::Undeclared => "undeclared",
            Self::Store => "store",
            Self::NotGranted => "not_granted",
        }
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// What a channel endpoint did with one envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Carried {
    /// Sent for the first time.
    Sent,
    /// Taken off the channel at the receiving component.
    Delivered,
    /// Sent again: its acknowledgement was overdue, or its first send failed.
    Redelivered,
    /// Lost: an `at_most_once` envelope whose send failed, or one discarded at the receiver.
    Dropped,
}

impl Carried {
    /// Every kind, in declaration order.
    pub const ALL: [Self; 4] = [
        Self::Sent,
        Self::Delivered,
        Self::Redelivered,
        Self::Dropped,
    ];

    /// Its name in a counter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Redelivered => "redelivered",
            Self::Dropped => "dropped",
        }
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// What came of one invocation of an `on_failure: retry` binding's command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Retried {
    /// One attempt was made: the first and every retry.
    Attempted,
    /// Every attempt the retry limit allows failed; the invocation is given up.
    Exhausted,
}

impl Retried {
    /// Every kind, in declaration order.
    pub const ALL: [Self; 2] = [Self::Attempted, Self::Exhausted];

    /// Its name in a counter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Attempted => "attempted",
            Self::Exhausted => "exhausted",
        }
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// What the timer did for one periodic binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Timed {
    /// A tick was yielded.
    Fired,
    /// A tick was yielded at or after the next deadline of its grid: it waited a whole period.
    Late,
    /// Deadlines dropped under `missed: one_pending_drop_excess`.
    Dropped,
}

impl Timed {
    /// Every kind, in declaration order.
    pub const ALL: [Self; 3] = [Self::Fired, Self::Late, Self::Dropped];

    /// Its name in a counter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fired => "fired",
            Self::Late => "late",
            Self::Dropped => "dropped",
        }
    }

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// A handle on a [`Telemetry`], given to the kernel's caller, the store, the channel endpoints
/// and the timer. The default records nothing.
#[derive(Clone, Default)]
pub struct Sink(Option<Arc<dyn Telemetry>>);

impl Sink {
    /// A sink recording into `telemetry`.
    pub fn new(telemetry: Arc<dyn Telemetry>) -> Self {
        Self(Some(telemetry))
    }

    /// Records `record`; does nothing for the default sink.
    pub fn record(&self, record: Record<'_>) {
        if let Some(telemetry) = &self.0 {
            telemetry.record(record);
        }
    }

    /// Records what a channel endpoint did with one envelope of `binding`.
    pub fn carried(&self, binding: &str, carried: Carried) {
        self.record(Record::Carried { binding, carried });
    }

    /// Records what came of one invocation of the retry binding `binding`.
    pub fn retried(&self, binding: &str, retried: Retried) {
        self.record(Record::Retried { binding, retried });
    }

    /// Records the decision of `command`, whose call started at `started` and took `elapsed`,
    /// `stored` of it in the stores it read and wrote ([`Counters::stored`](crate::Counters::stored)
    /// gained during the call): a [`Record::Decided`] of `elapsed` less `stored`.
    pub fn decided(&self, command: &str, started: Instant, elapsed: Duration, stored: Duration) {
        self.record(Record::Decided {
            command,
            started,
            elapsed: elapsed.saturating_sub(stored),
        });
    }

    /// Records one read of the view `view` that started at `started` and ends now: answered with
    /// `rows` rows, or refused where `rows` is `None`, as a [`Record::Viewed`]. Does nothing for
    /// the default sink, which then reads no clock.
    pub fn viewed(&self, view: &str, rows: Option<u64>, started: Instant) {
        if self.0.is_none() {
            return;
        }
        let (read, rows) = match rows {
            Some(rows) => (ViewRead::Answered, rows),
            None => (ViewRead::Refused, 0),
        };
        self.record(Record::Viewed {
            view,
            read,
            rows,
            started,
            elapsed: started.elapsed(),
        });
    }

    /// Records one envelope of `binding` whose command has run, sent at `started` and run
    /// `elapsed` later, as a [`Record::Delivered`].
    pub fn delivery(&self, binding: &str, started: Instant, elapsed: Duration) {
        self.record(Record::Delivered {
            binding,
            started,
            elapsed,
        });
    }

    /// Records one tick of `binding` whose command started `lag` after its `deadline`, as a
    /// [`Record::TickLag`].
    pub fn tick_lag(&self, binding: &str, deadline: Instant, lag: Duration) {
        self.record(Record::TickLag {
            binding,
            deadline,
            lag,
        });
    }

    /// Records what the timer did, `count` times, for `binding`.
    pub fn timed(&self, binding: &str, timed: Timed, count: u64) {
        if count > 0 {
            self.record(Record::Timed {
                binding,
                timed,
                count,
            });
        }
    }
}

impl fmt::Debug for Sink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0.is_some() {
            "Sink(recording)"
        } else {
            "Sink(none)"
        })
    }
}
