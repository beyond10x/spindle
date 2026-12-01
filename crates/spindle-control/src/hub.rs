//! What the control process knows, shared between the thread that supervises the instances and
//! the server: the deployment answer, the catalogues, the samples of the last [`WINDOW`], each
//! instance's last frame and the open streams.
//!
//! [`WINDOW`]: crate::WINDOW

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use hyper::body::Bytes;
use serde_json::Value;
use spindle_ingress::ReportableQueues;
use spindle_telemetry::{Catalogue, Frame};
use tokio::sync::mpsc;

use crate::answer::{Deployment, InstanceState, StateChange};
use crate::history::{Clock, History};

/// How many messages a stream may fall behind before further ones are dropped for it.
pub(crate) const STREAM_BACKLOG: usize = 4096;

struct Inner {
    deployment: Deployment,
    history: History,
    /// Each instance's last frame published as a sample, kept past the window: its counters are
    /// cumulative, so an instance that exited keeps its last counts. The frame of an instance
    /// that is not running holds no queue reading (`story:deployed-queue-gauges` D7): what waited
    /// in a process that ended no longer waits there.
    last: BTreeMap<String, Frame>,
    streams: Vec<mpsc::Sender<Bytes>>,
}

impl Inner {
    /// Whether `instance` is running.
    fn running(&self, instance: &str) -> bool {
        self.deployment
            .instances
            .iter()
            .any(|placed| placed.instance_id == instance && placed.state == InstanceState::Running)
    }
}

/// The shared state; every method takes the lock briefly and never waits on a stream.
pub(crate) struct Hub {
    inner: Mutex<Inner>,
    /// Each component's catalogue, as `GET /api/catalogue` answers it.
    catalogues: BTreeMap<String, String>,
    /// Each component's catalogue, which the frames of its instances are read by.
    typed: BTreeMap<String, Catalogue>,
    /// What each component may report of what waits in it, which the frames' readings are
    /// written by (`spindle_ingress::reportable_queues`).
    reportable: ReportableQueues,
    clock: Arc<dyn Clock>,
}

impl Hub {
    pub(crate) fn new(
        deployment: Deployment,
        typed: BTreeMap<String, Catalogue>,
        reportable: ReportableQueues,
        window: Duration,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let catalogues = typed
            .iter()
            .map(|(component, catalogue)| {
                (
                    component.clone(),
                    serde_json::to_string(catalogue).unwrap_or_default(),
                )
            })
            .collect();
        Self {
            inner: Mutex::new(Inner {
                deployment,
                history: History::new(window, Arc::clone(&clock)),
                last: BTreeMap::new(),
                streams: Vec::new(),
            }),
            catalogues,
            typed,
            reportable,
            clock,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// The deployment answer as JSON.
    pub(crate) fn deployment(&self) -> String {
        serde_json::to_string(&self.lock().deployment).unwrap_or_default()
    }

    /// The component and state of `instance`.
    pub(crate) fn instance(&self, instance: &str) -> Option<(String, InstanceState)> {
        self.lock()
            .deployment
            .instances
            .iter()
            .find(|candidate| candidate.instance_id == instance)
            .map(|found| (found.component.clone(), found.state))
    }

    /// Whether the deployment declares `component`, and the views it declares.
    pub(crate) fn views(&self, component: &str) -> Option<Vec<String>> {
        self.lock()
            .deployment
            .components
            .iter()
            .find(|candidate| candidate.name == component)
            .map(|found| found.views.clone())
    }

    /// The catalogue of `component` as JSON.
    pub(crate) fn catalogue(&self, component: &str) -> Option<&str> {
        self.catalogues.get(component).map(String::as_str)
    }

    /// A new stream: every held sample first, instance by instance and oldest first, then every
    /// sample and state change as it happens. The channel holds every held sample and
    /// [`STREAM_BACKLOG`] more, so the replay loses none.
    pub(crate) fn subscribe(&self) -> mpsc::Receiver<Bytes> {
        let mut inner = self.lock();
        let held = inner
            .history
            .instances()
            .into_iter()
            .map(|instance| inner.history.samples(&instance))
            .collect::<Vec<_>>();
        let count = held.iter().map(Vec::len).sum::<usize>();
        let (sender, receiver) = mpsc::channel(count + STREAM_BACKLOG);
        for sample in held.iter().flatten() {
            let _ = sender.try_send(message("sample", sample));
        }
        inner.streams.push(sender);
        receiver
    }

    /// Keeps `sample` of `instance` and sends it to every stream.
    #[cfg(test)]
    pub(crate) fn sample(&self, instance: &str, sample: Value) {
        publish(&mut self.lock(), instance, sample);
    }

    /// Publishes `frame` as a sample of its instance, as [`Hub::sample`] does, without its queue
    /// reading (`story:deployed-queue-gauges` D6), and keeps it as the instance's last frame where
    /// its sequence is higher than the one held: a frame of an older sequence, read late from a
    /// connection the sender has left, lowers no count. The kept frame keeps its reading only
    /// while the instance runs (D7). A frame that does not serialize is neither published nor
    /// kept.
    pub(crate) fn frame(&self, mut frame: Frame) {
        let Ok(mut sample) = serde_json::to_value(&frame) else {
            return;
        };
        if let Some(fields) = sample.as_object_mut() {
            fields.remove("queues");
        }
        let mut inner = self.lock();
        publish(&mut inner, &frame.instance_id, sample);
        let newer = inner
            .last
            .get(&frame.instance_id)
            .is_none_or(|held| frame.sequence > held.sequence);
        if newer {
            if !inner.running(&frame.instance_id) {
                frame.queues = None;
            }
            inner.last.insert(frame.instance_id.clone(), frame);
        }
    }

    /// `GET /__spindle/metrics`: the last frame of every instance with one, as Prometheus text
    /// (`spindle_ingress::deployment_exposition`), the queue gauges of each running instance among
    /// them.
    pub(crate) fn metrics(&self) -> String {
        let inner = self.lock();
        let instances = inner.last.iter().filter_map(|(instance, frame)| {
            let component = &inner
                .deployment
                .instances
                .iter()
                .find(|placed| placed.instance_id == *instance)?
                .component;
            Some((instance.as_str(), self.typed.get(component)?, frame))
        });
        spindle_ingress::deployment_exposition(instances, &self.reportable)
    }

    /// Moves `instance` to `to` and sends the change to every stream; nothing when it is already
    /// there. `started` records when it was launched.
    pub(crate) fn state(&self, instance: &str, to: InstanceState, started: Option<String>) {
        let at = spindle_telemetry::timestamp(self.clock.now());
        let mut inner = self.lock();
        let Some(found) = inner
            .deployment
            .instances
            .iter_mut()
            .find(|candidate| candidate.instance_id == instance)
        else {
            return;
        };
        if found.state == to {
            return;
        }
        let change = StateChange {
            instance_id: instance.to_owned(),
            from: found.state,
            to,
            at,
        };
        found.state = to;
        if started.is_some() {
            found.started_at = started;
        }
        if to != InstanceState::Running
            && let Some(last) = inner.last.get_mut(instance)
        {
            last.queues = None;
        }
        let value = serde_json::to_value(&change).unwrap_or_default();
        broadcast(&mut inner, &message("state", &value));
    }
}

/// Keeps `sample` of `instance` and sends it to every stream.
fn publish(inner: &mut Inner, instance: &str, sample: Value) {
    let bytes = message("sample", &sample);
    inner.history.push(instance, sample);
    broadcast(inner, &bytes);
}

fn message(event: &str, data: &Value) -> Bytes {
    Bytes::from(format!("event: {event}\ndata: {data}\n\n"))
}

/// Sends `bytes` to every stream; a stream that has closed is forgotten, and one that has fallen
/// [`STREAM_BACKLOG`] messages behind misses this one.
fn broadcast(inner: &mut Inner, bytes: &Bytes) {
    inner
        .streams
        .retain(|stream| match stream.try_send(bytes.clone()) {
            Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => true,
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{SystemClock, WINDOW};

    #[test]
    fn a_late_stream_is_replayed_every_held_sample() {
        let hub = Hub::new(
            Deployment {
                system: "s".to_owned(),
                components: Vec::new(),
                bindings: Vec::new(),
                instances: Vec::new(),
            },
            BTreeMap::new(),
            ReportableQueues::default(),
            WINDOW,
            Arc::new(SystemClock),
        );
        let held = STREAM_BACKLOG + 1_000;
        for sequence in 0..held {
            let instance = if sequence % 2 == 0 { "a-0" } else { "b-0" };
            hub.sample(
                instance,
                serde_json::json!({ "instance_id": instance, "sequence": sequence }),
            );
        }
        let mut stream = hub.subscribe();
        let mut replayed = 0;
        while stream.try_recv().is_ok() {
            replayed += 1;
        }
        assert_eq!(
            replayed, held,
            "a stream opened late is told every held sample"
        );
        hub.sample(
            "a-0",
            serde_json::json!({ "instance_id": "a-0", "sequence": held }),
        );
        assert!(stream.try_recv().is_ok(), "and then the live ones");
    }

    /// A clock the test moves by hand.
    struct Manual(Mutex<std::time::SystemTime>);

    impl Clock for Manual {
        fn now(&self) -> std::time::SystemTime {
            *self.0.lock().expect("the clock")
        }
    }

    /// story:control-process-metrics D5: an instance's last frame outlives the window its samples
    /// are kept for, so the exposition still writes its counts.
    #[test]
    fn an_instance_keeps_its_last_counts_past_the_window() {
        use spindle_telemetry::{
            Catalogue, Counter, CounterValue, Frame, Key, Kind, ResourceReading, Source,
        };

        let instance = |id: &str| crate::answer::DeployedInstance {
            instance_id: id.to_owned(),
            component: "c".to_owned(),
            target_kind: spindle_target::TargetKind::Process,
            target: "host".to_owned(),
            state: InstanceState::Running,
            requested: spindle_target::Resources::default(),
            started_at: None,
        };
        let catalogue = Catalogue {
            component: "c".to_owned(),
            counters: vec![Counter {
                name: "command.x.c.Open.opened".to_owned(),
                kind: Kind::Counter,
                source: Source::Kernel,
                key: Key::Outcome {
                    command: "x.c.Open".to_owned(),
                    outcome: "opened".to_owned(),
                },
            }],
        };
        let clock = Arc::new(Manual(Mutex::new(std::time::SystemTime::UNIX_EPOCH)));
        let hub = Hub::new(
            Deployment {
                system: "s".to_owned(),
                components: Vec::new(),
                bindings: Vec::new(),
                instances: vec![instance("a-0"), instance("b-0")],
            },
            BTreeMap::from([("c".to_owned(), catalogue)]),
            ReportableQueues::default(),
            WINDOW,
            clock.clone(),
        );
        let frame = |id: &str, opened: u64| Frame {
            instance_id: id.to_owned(),
            sequence: 0,
            at: "2026-11-29T10:00:00Z".to_owned(),
            period_ms: 1000,
            counters: vec![CounterValue {
                name: "command.x.c.Open.opened".to_owned(),
                value: opened,
            }],
            histograms: Vec::new(),
            recent: Vec::new(),
            resources: ResourceReading {
                cpu_seconds: 0.0,
                memory_bytes: 0,
                cpu_share: None,
                memory_share: None,
            },
            dropped_frames: 0,
            queues: None,
        };
        hub.frame(frame("a-0", 3));
        let line =
            r#"spindle_commands_total{command="x.c.Open",outcome="opened",placement="a-0"} 3"#;
        assert!(
            hub.metrics().lines().any(|held| held == line),
            "{}",
            hub.metrics()
        );

        *clock.0.lock().expect("the clock") += WINDOW + Duration::from_secs(1);
        hub.frame(frame("b-0", 0));
        let mut stream = hub.subscribe();
        let mut replayed = Vec::new();
        while let Ok(bytes) = stream.try_recv() {
            replayed.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        assert!(
            replayed.iter().all(|message| !message.contains("\"a-0\"")),
            "a-0's sample has left the window: {replayed:?}"
        );
        let text = hub.metrics();
        assert!(text.lines().any(|held| held == line), "{text}");
        assert!(
            !text.contains(r#"placement="b-0""#),
            "b-0 counted nothing: {text}"
        );
    }
}
