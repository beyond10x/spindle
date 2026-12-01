//! What waits in a host: the queue snapshot a scrape reads beside the host's thread
//! (`story:queue-families`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use ess_compiler::EssIr;
use spindle_channel::Sender;
use spindle_telemetry::{BindingGauge, OutboxReading, QueueReading};
use spindle_timer::{Clock, Instant, Timer};

use super::{Reader, accepting};

/// What waits in a host when it was taken, an immutable value: per component, the envelopes its
/// outbox and retry queue hold; per `at_least_once` binding, its envelopes sent and not yet
/// acknowledged; per periodic binding, the instant from which it has a tick pending.
///
/// While a [`super::Reader`] holds it, the host publishes a new one after each publish and flush,
/// each settle, and while a call of a component run on its own waits on its peers, each time it
/// reads its links again; each [`super::Host::advance`], [`super::Host::start`] and
/// [`super::Host::stop`], and when it hands out a reader; each only where what waits changed since
/// the last one ([`unchanged`]). With no reader holding it the host builds none. A reader hands
/// the last one published to a scrape ([`super::Reader::queues`]), which compares its instants
/// with the reader's clock.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Queues {
    /// One per component, in component order.
    pub outboxes: Vec<Outboxed>,
    /// One per `at_least_once` event binding a component publishes, by component, then in the
    /// order the specification's router lists them.
    pub unacknowledged: Vec<Unacknowledged>,
    /// One per periodic binding whose command a component accepts, in binding order.
    pub ticks: Vec<PendingTick>,
}

/// The envelopes one component has staged and not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outboxed {
    /// The component.
    pub component: String,
    /// The envelopes held in its outbox or waiting for another attempt
    /// ([`Sender::staged`]).
    pub envelopes: usize,
    /// The civil time the oldest of them was staged at ([`Sender::oldest_staged`]); `None`
    /// when none is.
    pub oldest: Option<SystemTime>,
}

/// The envelopes of one `at_least_once` binding sent and not yet acknowledged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unacknowledged {
    /// The component that sent them: the one whose event the binding carries.
    pub component: String,
    /// The domain of the command the binding invokes.
    pub domain: String,
    /// The binding id.
    pub binding: String,
    /// How many ([`Sender::unacknowledged_by_binding`]).
    pub envelopes: usize,
}

/// When one periodic binding has a tick pending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTick {
    /// The component that accepts the binding's command.
    pub component: String,
    /// The domain of the command the binding invokes.
    pub domain: String,
    /// The binding id.
    pub binding: String,
    /// The instant from which a tick is pending ([`Timer::pending_from`]): one is pending at
    /// every instant at or after it; `None` while none can be.
    pub from: Option<Instant>,
}

/// The queue snapshot of the components `senders` names, each with its [`Sender`], and of every
/// periodic binding of `timer` whose command one of them accepts, labelled from `ir`.
///
/// The one function a host builds its snapshot with; it reads and changes nothing.
pub fn queues<'a>(
    ir: &EssIr,
    senders: impl IntoIterator<Item = (&'a str, &'a Sender)>,
    timer: &Timer,
) -> Queues {
    let senders = senders.into_iter().collect::<Vec<_>>();
    let running = senders
        .iter()
        .map(|(component, _)| *component)
        .collect::<BTreeSet<_>>();
    let domains = ir
        .bindings()
        .values()
        .map(|binding| {
            (
                binding.name.as_str(),
                ir.command(&binding.command).domain.name().to_string(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let outboxes = senders
        .iter()
        .map(|(component, sender)| Outboxed {
            component: (*component).to_owned(),
            envelopes: sender.staged(),
            oldest: sender.oldest_staged(),
        })
        .collect();
    let unacknowledged = senders
        .iter()
        .flat_map(|(component, sender)| {
            sender
                .unacknowledged_by_binding()
                .into_iter()
                .map(|(route, envelopes)| Unacknowledged {
                    component: (*component).to_owned(),
                    domain: domains
                        .get(route.binding.as_str())
                        .cloned()
                        .unwrap_or_default(),
                    binding: route.binding.clone(),
                    envelopes,
                })
        })
        .collect();
    let ticks = ir
        .bindings()
        .values()
        .filter(|binding| binding.cause.periodic().is_some())
        .filter_map(|binding| {
            let component = accepting(ir, &binding.command.to_string())?;
            running.contains(component.as_str()).then(|| PendingTick {
                domain: domains
                    .get(binding.name.as_str())
                    .cloned()
                    .unwrap_or_default(),
                binding: binding.name.as_str().to_owned(),
                from: timer.pending_from(&binding.name),
                component,
            })
        })
        .collect();
    Queues {
        outboxes,
        unacknowledged,
        ticks,
    }
}

/// Whether `held`, a snapshot [`queues`] built of the same components and timer, is what it would
/// build of them now (`story:deployed-queue-gauges`): every outbox holds as many envelopes, the
/// oldest staged at the same instant, every `at_least_once` binding as many unacknowledged, and
/// every periodic binding has a tick pending from the same instant. It reads and changes nothing,
/// and builds no snapshot: an idle host that a reader holds compares, and publishes nothing new.
pub(super) fn unchanged<'a>(
    held: &Queues,
    ir: &EssIr,
    senders: impl IntoIterator<Item = (&'a str, &'a Sender)>,
    timer: &Timer,
) -> bool {
    let mut outboxes = held.outboxes.iter();
    let mut unacknowledged = held.unacknowledged.iter().peekable();
    for (component, sender) in senders {
        let same_outbox = outboxes.next().is_some_and(|outbox| {
            outbox.component == component
                && outbox.envelopes == sender.staged()
                && outbox.oldest == sender.oldest_staged()
        });
        if !same_outbox {
            return false;
        }
        if sender.unacknowledged() == 0 {
            while let Some(entry) = unacknowledged.next_if(|entry| entry.component == component) {
                if entry.envelopes != 0 {
                    return false;
                }
            }
        } else {
            for (route, envelopes) in sender.unacknowledged_by_binding() {
                let same = unacknowledged.next().is_some_and(|entry| {
                    entry.component == component
                        && entry.binding == route.binding
                        && entry.envelopes == envelopes
                });
                if !same {
                    return false;
                }
            }
        }
    }
    outboxes.next().is_none()
        && unacknowledged.next().is_none()
        && held.ticks.iter().all(|tick| {
            ir.bindings()
                .values()
                .find(|binding| binding.name.as_str() == tick.binding)
                .is_some_and(|binding| timer.pending_from(&binding.name) == tick.from)
        })
}

/// What an instance's telemetry frames carry of what waits in it (`story:deployed-queue-gauges`):
/// a [`Queues`] snapshot read at a clock's instant, as a scrape of a served run reads one, with
/// each entry listed from the first reading that finds it above 0, then in every reading, at 0
/// too (`story:queue-families` D5, kept here as a served run's recorder keeps it).
#[derive(Debug, Default)]
pub struct QueueListing {
    /// Whether the outbox's envelopes are listed.
    outbox: bool,
    /// Whether the age of its oldest envelope is listed, on its own: an envelope staged at the
    /// reading's instant waits at an age of 0.
    age: bool,
    unacknowledged: BTreeSet<String>,
    ticks: BTreeSet<String>,
}

impl QueueListing {
    /// A listing that has listed nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The reading of `queues` at `clock`'s instant: the envelopes of every outbox, and the age
    /// of the oldest, `clock.wall()` less the instant it was staged in whole microseconds, 0 where
    /// none waits or that instant is later; per `at_least_once` binding its envelopes sent and not
    /// acknowledged; per periodic binding 1 where the instant from which it has a tick pending is
    /// at or before `clock.now()`, else 0. Each entry is listed once a reading found it above 0,
    /// the outbox's age on its own ([`OutboxReading::oldest_age_us`]).
    pub fn reading(&mut self, queues: &Queues, clock: &dyn Clock) -> QueueReading {
        let (now, wall) = (clock.now(), clock.wall());
        let count = |held: usize| u64::try_from(held).unwrap_or(u64::MAX);
        let envelopes = queues
            .outboxes
            .iter()
            .map(|outbox| count(outbox.envelopes))
            .fold(0, u64::saturating_add);
        let oldest_age_us = queues
            .outboxes
            .iter()
            .filter_map(|outbox| wall.duration_since(outbox.oldest?).ok())
            .map(|age| u64::try_from(age.as_micros()).unwrap_or(u64::MAX))
            .max()
            .unwrap_or(0);
        self.age |= oldest_age_us > 0;
        self.outbox |= envelopes > 0 || self.age;
        QueueReading {
            outbox: self.outbox.then_some(OutboxReading {
                envelopes,
                oldest_age_us: self.age.then_some(oldest_age_us),
            }),
            unacknowledged: listed(
                &mut self.unacknowledged,
                queues
                    .unacknowledged
                    .iter()
                    .map(|waiting| (waiting.binding.as_str(), count(waiting.envelopes))),
            ),
            pending_ticks: listed(
                &mut self.ticks,
                queues.ticks.iter().map(|tick| {
                    let pending = tick.from.is_some_and(|from| from <= now);
                    (tick.binding.as_str(), u64::from(pending))
                }),
            ),
        }
    }
}

/// The gauges of `values`, one per binding in the order first seen, its values added, each kept
/// where `listing` holds it or it is above 0, which `listing` then holds.
fn listed<'a>(
    listing: &mut BTreeSet<String>,
    values: impl Iterator<Item = (&'a str, u64)>,
) -> Vec<BindingGauge> {
    let mut gauges: Vec<BindingGauge> = Vec::new();
    for (binding, value) in values {
        match gauges.iter_mut().find(|gauge| gauge.binding == binding) {
            Some(gauge) => gauge.value = gauge.value.saturating_add(value),
            None => gauges.push(BindingGauge {
                binding: binding.to_owned(),
                value,
            }),
        }
    }
    gauges.retain(|gauge| {
        if gauge.value > 0 {
            listing.insert(gauge.binding.clone());
        }
        listing.contains(&gauge.binding)
    });
    gauges
}

/// The source of a telemetry sender's queue readings (`spindle_telemetry::SenderOptions::
/// with_queues`) over `reader`: each call reads the snapshot its host last published
/// ([`Reader::queues`]) at the reader's clock, listed by one [`QueueListing`]. It holds `reader`,
/// so while it lives the host publishes a snapshot after its calls.
pub fn queue_source(reader: Reader) -> impl Fn() -> QueueReading + Send + Sync + 'static {
    let held = Mutex::new((reader, QueueListing::new()));
    move || {
        let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
        let (reader, listing) = &mut *held;
        let queues = reader.queues();
        listing.reading(&queues, reader.clock())
    }
}
