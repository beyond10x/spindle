//! What waits in a host: the queue snapshot a scrape reads beside the host's thread
//! (`story:queue-families`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

use ess_compiler::EssIr;
use spindle_channel::Sender;
use spindle_timer::{Instant, Timer};

use super::accepting;

/// What waits in a host when it was taken, an immutable value: per component, the envelopes its
/// outbox and retry queue hold; per `at_least_once` binding, its envelopes sent and not yet
/// acknowledged; per periodic binding, the instant from which it has a tick pending.
///
/// While a [`super::Reader`] holds it, the host publishes a new one after each publish and flush,
/// each settle, each [`super::Host::advance`], [`super::Host::start`] and [`super::Host::stop`],
/// and when it hands out a reader; with no reader holding it the host builds none. A reader hands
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
