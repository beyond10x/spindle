//! Which counters an instance of one component has, derived from the compiled IR.

use std::collections::BTreeSet;
use std::fmt;

use ess_compiler::EssIr;
use ess_compiler::ir::{ResolvedFailure, ResolvedRefusalAction};
use serde::Serialize;

use crate::port::{Carried, Failure, Retried, StoreOp, Timed, ViewRead};

/// Every counter and histogram an instance of one component reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Catalogue {
    /// The component.
    pub component: String,
    /// Its counters and histograms, in a stable order: commands, events, bindings, timers, store,
    /// views.
    pub counters: Vec<Counter>,
}

/// One entry of a [`Catalogue`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Counter {
    /// The dotted name, such as `command.rally.table.Tick.moved`.
    pub name: String,
    /// A counter or a histogram.
    pub kind: Kind,
    /// The part of the runtime that measures it.
    pub source: Source,
    /// What it counts, structured.
    #[serde(skip)]
    pub key: Key,
}

/// A monotonic count or a distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A monotonic count.
    Counter,
    /// Fixed buckets; see [`DURATION_BOUNDS_US`](crate::DURATION_BOUNDS_US).
    Histogram,
}

/// The part of the runtime that measures a counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Around `spindle_kernel::execute`.
    Kernel,
    /// The store port.
    Store,
    /// The channel endpoints.
    Channel,
    /// The timer.
    Timer,
    /// The host's view reads.
    View,
}

/// What a counter counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// `command.<Command>.<outcome>`: the model selected that declared outcome.
    Outcome {
        /// The command.
        command: String,
        /// The outcome.
        outcome: String,
    },
    /// `command.<Command>.failed.<kind>`: the command did not execute. Under `failed.store` with
    /// a commit whose outcome is unknown (`spindle_kernel::StoreError::Unknown`), its effect may
    /// have been written.
    Failed {
        /// The command.
        command: String,
        /// Why.
        failure: Failure,
    },
    /// `command.<Command>.duration_us`: how long `execute` took, in microseconds.
    Duration {
        /// The command.
        command: String,
    },
    /// `event.<Event>.appended`.
    Appended {
        /// The event.
        event: String,
    },
    /// `binding.<binding>.<sent|delivered|redelivered|dropped>`.
    Carried {
        /// The binding.
        binding: String,
        /// What happened to the envelope.
        carried: Carried,
    },
    /// `binding.<binding>.<attempted|exhausted>`, for a binding that retries (`on_failure: retry`,
    /// or an `on_refusal` policy that retries some refusal) at the
    /// component that invokes its command.
    Retried {
        /// The binding.
        binding: String,
        /// What came of the invocation.
        retried: Retried,
    },
    /// `timer.<binding>.<fired|late|dropped>`.
    Timed {
        /// The binding.
        binding: String,
        /// What the timer did.
        timed: Timed,
    },
    /// `store.rows_written`.
    RowsWritten,
    /// `store.bytes_written`.
    BytesWritten,
    /// `command.<Command>.decision.duration_us`: how long the kernel took to decide the command,
    /// the store's time left out ([`Record::Decided`](crate::Record::Decided)), in microseconds.
    Decision {
        /// The command's domain.
        domain: String,
        /// The command.
        command: String,
    },
    /// `store.<Entity>.<read|append>.duration_us`, or `event.<Event>.append.duration_us` for
    /// [`StoreOp::AppendEvent`]: how long the store took over each load or scan of an entity, or
    /// each write of one or of an event without a row that it landed
    /// ([`Record::Stored`](crate::Record::Stored)), in microseconds.
    Stored {
        /// The domain of the entity or event.
        domain: String,
        /// The entity, or the event.
        name: String,
        /// What the store did.
        op: StoreOp,
    },
    /// `view.<View>.<answered|refused>`: the reads of a view whose source entity the component
    /// owns, by what came of each ([`Record::Viewed`](crate::Record::Viewed)).
    ViewReads {
        /// The view's domain.
        domain: String,
        /// The view.
        view: String,
        /// What came of the read.
        read: ViewRead,
    },
    /// `view.<View>.duration_us`: how long each read of the view took, answered or refused, in
    /// microseconds.
    ViewDuration {
        /// The view's domain.
        domain: String,
        /// The view.
        view: String,
    },
    /// `view.<View>.rows_returned`: the rows the view's answered reads returned, the rows of each
    /// page and not its total.
    RowsReturned {
        /// The view's domain.
        domain: String,
        /// The view.
        view: String,
    },
    /// `binding.<binding>.delivery.duration_us`: how long each envelope of an event binding took
    /// from its sender to its command having run at the component that accepts the command
    /// ([`Record::Delivered`](crate::Record::Delivered)), in microseconds.
    Delivery {
        /// The domain of the command the binding invokes: ESS declares bindings above the
        /// domains.
        domain: String,
        /// The binding.
        binding: String,
    },
    /// `binding.<binding>.tick_lag_us`: how long after its deadline each tick's command of a
    /// periodic binding started ([`Record::TickLag`](crate::Record::TickLag)), in microseconds.
    TickLag {
        /// The domain of the command the binding invokes.
        domain: String,
        /// The binding.
        binding: String,
    },
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Counter => "counter",
            Self::Histogram => "histogram",
        })
    }
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Kernel => "kernel",
            Self::Store => "store",
            Self::Channel => "channel",
            Self::Timer => "timer",
            Self::View => "view",
        })
    }
}

/// The catalogue of `component` in `ir`; `None` when `ir` has no such component.
///
/// Derived as capabilities are: one counter per outcome of each command the component accepts
/// and per way the kernel can fail to execute it, a duration and a decision histogram per
/// command, one counter and one append histogram per event it publishes or its commands emit,
/// the channel counters of each event binding that starts or ends at it, the retry counters of
/// each `on_failure: retry` binding whose command it accepts, a delivery histogram per event
/// binding whose command it accepts, the timer counters and a tick lag histogram of each periodic
/// binding whose command it accepts, and the store counters where it owns an entity, with a read
/// and an append histogram per entity it owns, and, per view whose source entity it owns, a
/// counter of answered and one of refused reads, one of the rows they returned and a read
/// histogram: the component that owns a view's source is the one whose store the host reads it
/// from.
pub fn catalogue(ir: &EssIr, component: &str) -> Option<Catalogue> {
    let declared = ir
        .components()
        .values()
        .find(|candidate| candidate.name.as_str() == component)?;
    let mut counters = Vec::new();
    let mut add = |key: Key| {
        let (name, kind, source) = describe(&key);
        counters.push(Counter {
            name,
            kind,
            source,
            key,
        });
    };

    let mut events = declared
        .publishes
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    for accepted in &declared.accepts {
        let command = accepted.to_string();
        for outcome in &ir.command(accepted).outcomes {
            add(Key::Outcome {
                command: command.clone(),
                outcome: outcome.name.to_string(),
            });
            events.extend(outcome.emits.iter().map(ToString::to_string));
        }
        for failure in Failure::ALL {
            if failure != Failure::UnknownCommand {
                add(Key::Failed {
                    command: command.clone(),
                    failure,
                });
            }
        }
        add(Key::Duration {
            command: command.clone(),
        });
        add(Key::Decision {
            domain: ir.command(accepted).domain.name().to_string(),
            command,
        });
    }
    for event in events {
        let domain = ir
            .events()
            .values()
            .find(|declared| declared.name.to_string() == event)
            .map(|declared| declared.domain.name().to_string())
            .unwrap_or_default();
        add(Key::Appended {
            event: event.clone(),
        });
        add(Key::Stored {
            domain,
            name: event,
            op: StoreOp::AppendEvent,
        });
    }

    let publishes = |event: &str| {
        declared
            .publishes
            .iter()
            .any(|published| published.to_string() == event)
    };
    let accepts = |command: &str| {
        declared
            .accepts
            .iter()
            .any(|accepted| accepted.to_string() == command)
    };
    for binding in ir.bindings().values() {
        let Some(event) = binding.cause.event() else {
            continue;
        };
        let name = binding.name.as_str();
        let sends = publishes(&event.to_string());
        let receives = accepts(&binding.command.to_string());
        for carried in Carried::ALL {
            let measured = match carried {
                Carried::Sent | Carried::Redelivered => sends,
                Carried::Delivered => receives,
                Carried::Dropped => sends || receives,
            };
            if measured {
                add(Key::Carried {
                    binding: name.to_owned(),
                    carried,
                });
            }
        }
        let retries = match binding.on_failure() {
            ResolvedFailure::Retry => true,
            ResolvedFailure::ByRefusal { policy } => policy
                .actions()
                .any(|action| matches!(action, ResolvedRefusalAction::Retry { bound: None })),
            _ => false,
        };
        if receives && retries {
            for retried in Retried::ALL {
                add(Key::Retried {
                    binding: name.to_owned(),
                    retried,
                });
            }
        }
        if receives {
            add(Key::Delivery {
                domain: ir.command(&binding.command).domain.name().to_string(),
                binding: name.to_owned(),
            });
        }
    }
    for binding in ir.bindings().values() {
        if binding.cause.periodic().is_some() && accepts(&binding.command.to_string()) {
            for timed in Timed::ALL {
                add(Key::Timed {
                    binding: binding.name.as_str().to_owned(),
                    timed,
                });
            }
            add(Key::TickLag {
                domain: ir.command(&binding.command).domain.name().to_string(),
                binding: binding.name.as_str().to_owned(),
            });
        }
    }
    let owned = ir
        .entities()
        .values()
        .filter(|entity| declared.owns.contains(&entity.domain))
        .collect::<Vec<_>>();
    if !owned.is_empty() {
        add(Key::RowsWritten);
        add(Key::BytesWritten);
    }
    for entity in owned {
        for op in [StoreOp::Read, StoreOp::Append] {
            add(Key::Stored {
                domain: entity.domain.name().to_string(),
                name: entity.name.to_string(),
                op,
            });
        }
    }
    for view in ir
        .views()
        .values()
        .filter(|view| declared.owns.contains(&ir.entity(&view.source).domain))
    {
        let domain = view.domain.name().to_string();
        let name = view.name.to_string();
        for read in ViewRead::ALL {
            add(Key::ViewReads {
                domain: domain.clone(),
                view: name.clone(),
                read,
            });
        }
        add(Key::ViewDuration {
            domain: domain.clone(),
            view: name.clone(),
        });
        add(Key::RowsReturned { domain, view: name });
    }

    Some(Catalogue {
        component: declared.name.as_str().to_owned(),
        counters,
    })
}

fn describe(key: &Key) -> (String, Kind, Source) {
    match key {
        Key::Outcome { command, outcome } => (
            format!("command.{command}.{outcome}"),
            Kind::Counter,
            Source::Kernel,
        ),
        Key::Failed { command, failure } => (
            format!("command.{command}.failed.{}", failure.as_str()),
            Kind::Counter,
            Source::Kernel,
        ),
        Key::Duration { command } => (
            format!("command.{command}.duration_us"),
            Kind::Histogram,
            Source::Kernel,
        ),
        Key::Appended { event } => (
            format!("event.{event}.appended"),
            Kind::Counter,
            Source::Store,
        ),
        Key::Carried { binding, carried } => (
            format!("binding.{binding}.{}", carried.as_str()),
            Kind::Counter,
            Source::Channel,
        ),
        Key::Retried { binding, retried } => (
            format!("binding.{binding}.{}", retried.as_str()),
            Kind::Counter,
            Source::Channel,
        ),
        Key::Timed { binding, timed } => (
            format!("timer.{binding}.{}", timed.as_str()),
            Kind::Counter,
            Source::Timer,
        ),
        Key::RowsWritten => (
            "store.rows_written".to_owned(),
            Kind::Counter,
            Source::Store,
        ),
        Key::BytesWritten => (
            "store.bytes_written".to_owned(),
            Kind::Counter,
            Source::Store,
        ),
        Key::Decision { command, .. } => (
            format!("command.{command}.decision.duration_us"),
            Kind::Histogram,
            Source::Kernel,
        ),
        Key::Stored { name, op, .. } => (
            match op {
                StoreOp::Read | StoreOp::Append => {
                    format!("store.{name}.{}.duration_us", op.as_str())
                }
                StoreOp::AppendEvent => format!("event.{name}.append.duration_us"),
            },
            Kind::Histogram,
            Source::Store,
        ),
        Key::ViewReads { view, read, .. } => (
            format!("view.{view}.{}", read.as_str()),
            Kind::Counter,
            Source::View,
        ),
        Key::ViewDuration { view, .. } => (
            format!("view.{view}.duration_us"),
            Kind::Histogram,
            Source::View,
        ),
        Key::RowsReturned { view, .. } => (
            format!("view.{view}.rows_returned"),
            Kind::Counter,
            Source::View,
        ),
        Key::Delivery { binding, .. } => (
            format!("binding.{binding}.delivery.duration_us"),
            Kind::Histogram,
            Source::Channel,
        ),
        Key::TickLag { binding, .. } => (
            format!("binding.{binding}.tick_lag_us"),
            Kind::Histogram,
            Source::Timer,
        ),
    }
}
