//! The two ends a component holds: a sender for the events it publishes, a receiver for the
//! commands bound to it.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Bound;
use std::time::{Duration, SystemTime};

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use std::time::Instant;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use web_time::Instant;

use ess_domain::binding::{Delivery, Failure};

use crate::channel::{Channel, ChannelError};
use crate::model::{DeliveryId, Envelope, Event, Frame};
use crate::outbox::Outbox;
use crate::route::{MappingError, Route, Router};
use spindle_telemetry::{Carried, Sink};

/// How long an `at_least_once` envelope waits for its acknowledgement unless configured.
pub const DEFAULT_ACKNOWLEDGEMENT_TIMEOUT: Duration = Duration::from_secs(1);

/// A binding an event triggered whose command input could not be filled from it, or whose `where`
/// condition the event leaves undecided ([`MappingError::Undecided`]): no envelope was staged for
/// it and its command is not invoked: zero attempts, no retry. The event's other bindings still
/// run. ESS 0.86.0's interpreter calls this an unmet input obligation only for a
/// binding with `on_refusal` and answers every other one unsupported (`interpret/bindings.rs`);
/// what Spindle does instead is a runtime decision, `docs/design/spindle.md` § 11 (unmet binding
/// input).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmet {
    /// The binding.
    pub binding: String,
    /// The component that accepts its command.
    pub to: String,
    /// The command it would have invoked.
    pub command: String,
    /// Why the input could not be filled.
    pub error: MappingError,
}

struct InFlight {
    envelope: Envelope,
    sent_at: Instant,
}

/// The publishing side of a component: maps its events, holds them in the outbox until their
/// state is durable, sends them, and redelivers unacknowledged `at_least_once` envelopes.
///
/// Each destination is served on its own: a destination whose channel fails is reported in
/// [`ChannelError::Destinations`] and does not stop the call from serving the others.
///
/// The [`DeliveryId`]s a sender mints are unique within that sender only. They start again at 1
/// in a new sender, so after a restart they are not a dedup key: a receiver that must recognise a
/// command across restarts keys it on the command's own identity, as the overlay names it.
pub struct Sender {
    component: String,
    router: Router,
    outbox: Outbox,
    channels: BTreeMap<String, Box<dyn Channel>>,
    in_flight: BTreeMap<DeliveryId, InFlight>,
    /// Envelopes waiting for another attempt, each with the civil time it was staged at.
    retry: Vec<(SystemTime, Envelope)>,
    timeout: Duration,
    next: u64,
    sink: Sink,
    unmet: Vec<Unmet>,
}

impl Sender {
    /// A sender for `component`'s events.
    pub fn new(component: &str, router: Router) -> Result<Self, ChannelError> {
        if router.publishes(component).is_none() {
            return Err(ChannelError::UnknownComponent(component.to_owned()));
        }
        Ok(Self {
            component: component.to_owned(),
            router,
            outbox: Outbox::default(),
            channels: BTreeMap::new(),
            in_flight: BTreeMap::new(),
            retry: Vec::new(),
            timeout: DEFAULT_ACKNOWLEDGEMENT_TIMEOUT,
            next: 1,
            sink: Sink::default(),
            unmet: Vec::new(),
        })
    }

    /// How long an `at_least_once` envelope may go unacknowledged before it is redelivered.
    /// `Duration::MAX` never redelivers.
    #[must_use]
    pub fn with_acknowledgement_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Records every envelope sent, redelivered or dropped into `sink`, by binding.
    #[must_use]
    pub fn with_telemetry(mut self, sink: Sink) -> Self {
        self.sink = sink;
        self
    }

    /// Carries envelopes for `component` on `channel`, replacing any channel connected to it.
    pub fn connect(&mut self, component: &str, channel: impl Channel + 'static) {
        self.channels
            .insert(component.to_owned(), Box::new(channel));
    }

    /// Maps `event`, produced by the state at log `position`, and stages one envelope per binding
    /// it triggers; returns how many.
    ///
    /// `staged_at` is the publishing host's civil time, from its clock: each envelope keeps it
    /// until it is sent, and [`Self::oldest_staged`] answers the oldest. The sender reads no
    /// clock for it.
    ///
    /// Refused, with nothing staged, when the component does not publish the event, or when a
    /// binding leads to a component no channel is connected to. A binding whose `where` condition
    /// is false for the event stages nothing and reports nothing ([`Route::holds`]). A binding
    /// whose input the event does not fill, or whose condition is undecided, stages nothing and is
    /// held as [`Unmet`] until [`Self::take_unmet`]; the event's other bindings are staged.
    ///
    /// [`Route::holds`]: crate::Route::holds
    pub fn publish(
        &mut self,
        position: u64,
        event: Event,
        staged_at: SystemTime,
    ) -> Result<usize, ChannelError> {
        let publishes = self
            .router
            .publishes(&self.component)
            .is_some_and(|events| events.contains(&event.name));
        if !publishes {
            return Err(ChannelError::NotPublished {
                component: self.component.clone(),
                event: event.name,
            });
        }
        let triggered = self
            .router
            .routes()
            .iter()
            .filter(|route| route.event == event.name)
            .map(|route| (route, route.invoke(&event)))
            .collect::<Vec<_>>();
        if let Some((route, _)) = triggered
            .iter()
            .find(|(route, _)| !self.channels.contains_key(&route.to))
        {
            return Err(ChannelError::NotConnected {
                binding: route.binding.clone(),
                component: route.to.clone(),
            });
        }
        let mut envelopes = Vec::with_capacity(triggered.len());
        for (route, mapped) in triggered {
            let command = match mapped {
                Ok(Some(command)) => command,
                Ok(None) => continue,
                Err(error) => {
                    self.unmet.push(Unmet {
                        binding: route.binding.clone(),
                        to: route.to.clone(),
                        command: route.command.clone(),
                        error,
                    });
                    continue;
                }
            };
            envelopes.push(Envelope {
                id: DeliveryId(self.next),
                binding: route.binding.clone(),
                from: self.component.clone(),
                to: route.to.clone(),
                delivery: route.delivery,
                on_failure: route.on_failure,
                attempt: 1,
                command,
                sent_at_us: None,
            });
            self.next += 1;
        }
        let staged = envelopes.len();
        for envelope in envelopes {
            self.outbox.stage(position, staged_at, envelope);
        }
        Ok(staged)
    }

    /// Stages `event` again, as [`Self::publish`] stages it, but only for the `at_least_once`
    /// bindings it triggers to a component other than this sender's own; returns how many. After
    /// a restart, an event the component's store committed whose envelopes were not acknowledged
    /// is staged this way from its log (`story:committed-events-survive-restart`, D2): an
    /// `at_most_once` envelope not sent before the restart is lost, as its delivery allows.
    ///
    /// An event the component does not publish stages nothing and is no error. A binding whose
    /// `where` condition is false, or whose input the event does not fill, stages nothing: it was
    /// reported when the event was first published.
    ///
    /// # Errors
    /// [`ChannelError::NotConnected`] when a binding it restages leads to a component no channel
    /// is connected to; nothing is staged then.
    pub fn restage(
        &mut self,
        position: u64,
        event: Event,
        staged_at: SystemTime,
    ) -> Result<usize, ChannelError> {
        let publishes = self
            .router
            .publishes(&self.component)
            .is_some_and(|events| events.contains(&event.name));
        if !publishes {
            return Ok(0);
        }
        let routes = self
            .router
            .routes()
            .iter()
            .filter(|route| {
                route.event == event.name
                    && route.delivery == Delivery::AtLeastOnce
                    && route.to != self.component
            })
            .collect::<Vec<_>>();
        if let Some(route) = routes
            .iter()
            .find(|route| !self.channels.contains_key(&route.to))
        {
            return Err(ChannelError::NotConnected {
                binding: route.binding.clone(),
                component: route.to.clone(),
            });
        }
        let mut envelopes = Vec::with_capacity(routes.len());
        for route in routes {
            let Ok(Some(command)) = route.invoke(&event) else {
                continue;
            };
            envelopes.push(Envelope {
                id: DeliveryId(self.next),
                binding: route.binding.clone(),
                from: self.component.clone(),
                to: route.to.clone(),
                delivery: route.delivery,
                on_failure: route.on_failure,
                attempt: 1,
                command,
                sent_at_us: None,
            });
            self.next += 1;
        }
        let staged = envelopes.len();
        for envelope in envelopes {
            self.outbox.stage(position, staged_at, envelope);
        }
        Ok(staged)
    }

    /// The [`DeliveryId`] the next envelope this sender stages carries. Ids are minted one after
    /// another, so the envelopes one [`publish`](Self::publish) staged carry every id from the one
    /// this answers before it up to, not including, the one it answers after it. Reads only.
    pub fn next_delivery(&self) -> DeliveryId {
        DeliveryId(self.next)
    }

    /// Every binding whose input was unmet since the last call, in the order published; each is
    /// returned once.
    pub fn take_unmet(&mut self) -> Vec<Unmet> {
        std::mem::take(&mut self.unmet)
    }

    /// The state through log position `through` is durable.
    pub fn mark_durable(&mut self, through: u64) {
        self.outbox.mark_durable(through);
    }

    /// Sends every envelope waiting for another attempt, then every envelope whose state is
    /// durable; returns how many were sent.
    ///
    /// `sent_at` is the sending host's civil time, from its clock: each envelope sent for the
    /// first time carries it ([`Envelope::sent_at_us`]), and keeps it on every later attempt, so
    /// the receiver times its delivery from the first send. The sender reads no clock for it.
    ///
    /// Every envelope is attempted. When a send fails:
    ///
    /// - an `at_least_once` envelope was tracked before it was sent, so it is redelivered once its
    ///   acknowledgement is overdue;
    /// - an `at_most_once` envelope whose binding says `on_failure: retry` waits for the next
    ///   [`flush`](Self::flush) or [`redeliver`](Self::redeliver);
    /// - any other `at_most_once` envelope is lost.
    ///
    /// Failures come back together in [`ChannelError::Destinations`], with the count sent to the
    /// other destinations.
    pub fn flush(&mut self, sent_at: SystemTime) -> Result<usize, ChannelError> {
        let now = Instant::now();
        let sent_at_us = sent_at
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()
            .map(|since| u64::try_from(since.as_micros()).unwrap_or(u64::MAX));
        let mut pending = std::mem::take(&mut self.retry);
        pending.extend(self.outbox.release());
        let mut sent = 0;
        let mut failures = Vec::new();
        for (staged_at, mut envelope) in pending {
            if envelope.sent_at_us.is_none() {
                envelope.sent_at_us = sent_at_us;
            }
            if envelope.delivery == Delivery::AtLeastOnce {
                self.in_flight.insert(
                    envelope.id,
                    InFlight {
                        envelope: envelope.clone(),
                        sent_at: now,
                    },
                );
            }
            self.attempt(staged_at, envelope, &mut sent, &mut failures);
        }
        settle(sent, failures)
    }

    /// Reads acknowledgements; returns how many settled an envelope still in flight.
    ///
    /// Waits up to `wait` on each connected channel for the first frame, then takes what is
    /// already there. An acknowledgement for an envelope already settled, or never sent, is
    /// ignored. A channel that fails is reported in [`ChannelError::Destinations`], with the
    /// count settled on the others, which are read all the same.
    pub fn collect_acknowledgements(&mut self, wait: Duration) -> Result<usize, ChannelError> {
        let mut settled = 0;
        let mut failures = Vec::new();
        for (component, channel) in &mut self.channels {
            let mut patience = wait;
            loop {
                match channel.receive(patience) {
                    Ok(None) => break,
                    Ok(Some(Frame::Acknowledge(id))) => {
                        if self.in_flight.remove(&id).is_some() {
                            settled += 1;
                        }
                    }
                    Ok(Some(Frame::Deliver(envelope))) => {
                        failures.push((
                            component.clone(),
                            ChannelError::Unexpected {
                                at: "sender",
                                frame: format!("an envelope from binding {}", envelope.binding),
                            },
                        ));
                        break;
                    }
                    Err(error) => {
                        failures.push((component.clone(), error));
                        break;
                    }
                }
                patience = Duration::ZERO;
            }
        }
        settle(settled, failures)
    }

    /// Resends every envelope waiting for another attempt, and every `at_least_once` envelope
    /// whose acknowledgement is overdue at `now`; returns how many were sent. Failures come back
    /// as [`flush`](Self::flush) returns them.
    pub fn redeliver(&mut self, now: Instant) -> Result<usize, ChannelError> {
        let mut resent = 0;
        let mut failures = Vec::new();
        for (staged_at, envelope) in std::mem::take(&mut self.retry) {
            self.attempt(staged_at, envelope, &mut resent, &mut failures);
        }
        let timeout = self.timeout;
        for flight in self.in_flight.values_mut() {
            let overdue = flight
                .sent_at
                .checked_add(timeout)
                .is_some_and(|due| due <= now);
            if !overdue {
                continue;
            }
            flight.envelope.attempt += 1;
            flight.sent_at = now;
            match send(&mut self.channels, flight.envelope.clone()) {
                Ok(()) => {
                    self.sink
                        .carried(&flight.envelope.binding, Carried::Redelivered);
                    resent += 1;
                }
                Err(failure) => failures.push(failure),
            }
        }
        settle(resent, failures)
    }

    /// Envelopes not yet sent: held in the outbox, or waiting for another attempt.
    pub fn staged(&self) -> usize {
        self.outbox.len() + self.retry.len()
    }

    /// The civil time the oldest envelope not yet sent was staged at ([`Self::publish`]): of those
    /// [`Self::staged`] counts; `None` when none is. Envelopes sent and not yet acknowledged do
    /// not count.
    pub fn oldest_staged(&self) -> Option<SystemTime> {
        self.retry
            .iter()
            .map(|(staged_at, _)| *staged_at)
            .chain(self.outbox.oldest())
            .min()
    }

    /// `at_least_once` envelopes sent and not yet acknowledged.
    pub fn unacknowledged(&self) -> usize {
        self.in_flight.len()
    }

    /// Every `at_least_once` binding whose event this sender's component publishes, in the
    /// router's order, with how many of its envelopes were sent and not yet acknowledged, 0
    /// included. Reads only, and each envelope in flight once: its cost grows with the envelopes
    /// plus the bindings, not with their product.
    pub fn unacknowledged_by_binding(&self) -> Vec<(&Route, usize)> {
        let mut waiting = BTreeMap::<&str, usize>::new();
        for flight in self.in_flight.values() {
            *waiting.entry(flight.envelope.binding.as_str()).or_default() += 1;
        }
        self.router
            .routes()
            .iter()
            .filter(|route| route.from == self.component && route.delivery == Delivery::AtLeastOnce)
            .map(|route| {
                let count = waiting.get(route.binding.as_str()).copied().unwrap_or(0);
                (route, count)
            })
            .collect()
    }

    /// One send; on failure, an `at_most_once` envelope under `on_failure: retry` waits for the
    /// next attempt, keeping `staged_at`, the civil time it was staged at.
    fn attempt(
        &mut self,
        staged_at: SystemTime,
        envelope: Envelope,
        sent: &mut usize,
        failures: &mut Vec<(String, ChannelError)>,
    ) {
        let again = (envelope.delivery == Delivery::AtMostOnce
            && envelope.on_failure == Failure::Retry)
            .then(|| envelope.clone());
        // Every envelope a sender holds was mapped by its router, so the binding is recorded under
        // the router's own name for it, and no send copies a string to record it.
        let binding = match self.router.route(&envelope.binding) {
            Some(route) => Cow::Borrowed(route.binding.as_str()),
            None => Cow::Owned(envelope.binding.clone()),
        };
        let first = envelope.attempt == 1;
        let tracked = envelope.delivery == Delivery::AtLeastOnce;
        match send(&mut self.channels, envelope) {
            Ok(()) => {
                self.sink.carried(
                    &binding,
                    if first {
                        Carried::Sent
                    } else {
                        Carried::Redelivered
                    },
                );
                *sent += 1;
            }
            Err(failure) => {
                match again {
                    Some(mut envelope) => {
                        envelope.attempt += 1;
                        self.retry.push((staged_at, envelope));
                    }
                    None if !tracked => self.sink.carried(&binding, Carried::Dropped),
                    None => {}
                }
                failures.push(failure);
            }
        }
    }
}

/// Sends `envelope` on its destination's channel; a failure comes back with the destination,
/// copied only then.
fn send(
    channels: &mut BTreeMap<String, Box<dyn Channel>>,
    envelope: Envelope,
) -> Result<(), (String, ChannelError)> {
    let to = envelope.to.as_str();
    match channels
        .range_mut::<str, _>((Bound::Included(to), Bound::Included(to)))
        .next()
    {
        Some((component, channel)) => channel
            .send(Frame::Deliver(envelope))
            .map_err(|error| (component.clone(), error)),
        None => Err((
            envelope.to.clone(),
            ChannelError::NotConnected {
                binding: envelope.binding,
                component: envelope.to,
            },
        )),
    }
}

fn settle(done: usize, failures: Vec<(String, ChannelError)>) -> Result<usize, ChannelError> {
    if failures.is_empty() {
        Ok(done)
    } else {
        Err(ChannelError::Destinations { done, failures })
    }
}

/// The receiving side of a component: takes envelopes addressed to it and acknowledges the
/// `at_least_once` ones once their command was taken.
///
/// A redelivered envelope carries the id it was first sent with; recognising a duplicate is the
/// receiving component's, as the design's step semantics say.
pub struct Receiver {
    component: String,
    channel: Box<dyn Channel>,
    sink: Sink,
}

impl Receiver {
    /// A receiver for `component` on `channel`.
    pub fn new(component: &str, channel: impl Channel + 'static) -> Self {
        Self {
            component: component.to_owned(),
            channel: Box::new(channel),
            sink: Sink::default(),
        }
    }

    /// Records every envelope delivered or discarded into `sink`, by binding.
    #[must_use]
    pub fn with_telemetry(mut self, sink: Sink) -> Self {
        self.sink = sink;
        self
    }

    /// The next envelope, waiting at most `wait`; `None` when none arrived.
    pub fn receive(&mut self, wait: Duration) -> Result<Option<Envelope>, ChannelError> {
        let envelope = self.take(wait)?;
        if let Some(envelope) = &envelope {
            self.sink.carried(&envelope.binding, Carried::Delivered);
        }
        Ok(envelope)
    }

    /// Takes every envelope already waiting off the channel without handing it on; returns how
    /// many. Each is recorded as dropped, not delivered.
    pub fn discard(&mut self) -> Result<usize, ChannelError> {
        let mut discarded = 0;
        while let Some(envelope) = self.take(Duration::ZERO)? {
            self.sink.carried(&envelope.binding, Carried::Dropped);
            discarded += 1;
        }
        Ok(discarded)
    }

    fn take(&mut self, wait: Duration) -> Result<Option<Envelope>, ChannelError> {
        match self.channel.receive(wait)? {
            None => Ok(None),
            Some(Frame::Deliver(envelope)) if envelope.to == self.component => Ok(Some(envelope)),
            Some(Frame::Deliver(envelope)) => Err(ChannelError::Misrouted {
                component: self.component.clone(),
                to: envelope.to,
            }),
            Some(Frame::Acknowledge(id)) => Err(ChannelError::Unexpected {
                at: "receiver",
                frame: format!("an acknowledgement of {}", id.0),
            }),
        }
    }

    /// Acknowledges an `at_least_once` envelope; does nothing for an `at_most_once` one.
    pub fn acknowledge(&mut self, envelope: &Envelope) -> Result<(), ChannelError> {
        match envelope.delivery {
            Delivery::AtLeastOnce => self.channel.send(Frame::Acknowledge(envelope.id)),
            Delivery::AtMostOnce => Ok(()),
        }
    }
}
