//! Adversary cases of wave 45 unit U1 (`story:queue-families`, D1, D8): the cost of the queue
//! snapshot a host builds after every publish and flush and every settle, measured on a
//! component with many `at_least_once` bindings and a backlog of envelopes not acknowledged.
//!
//! The host builds it on every call that settles, `Host::deliver` included, which a component run
//! on its own (`run --component`) calls in its polling loop whether or not anything reads the
//! snapshot.
//!
//! Round 2 of the unit (`story:queue-families`) replaced the first case's wall-clock bound
//! (100 µs per snapshot, which a loaded runner overshoots) with the growth of the cost: the
//! snapshot of ten times the bindings, each with as many envelopes, costs about ten times as
//! much, not a hundred.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use ess_compiler::EssIr;
use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_channel::{Event, Router, Sender, in_process};
use spindle_host::{Host, ManualClock, Queues};
use spindle_timer::{Clock as _, Timer};

/// The bindings of the small backlog and of the large one: ten times as many.
const SMALL: usize = 10;
const LARGE: usize = 100;
/// The events published to each, every one sent once per binding and not acknowledged.
const PUBLISHED: usize = 50;
/// How many snapshots of each are timed, alternately; the fastest of each counts, which no
/// other process on the machine makes faster.
const ROUNDS: usize = 60;
/// The most the large snapshot may cost, as a multiple of the small one. A snapshot whose cost
/// grows with the envelopes alone costs about ten times as much (5,000 envelopes and 100
/// bindings against 500 and 10); one that scans every envelope once per binding costs a hundred
/// times as much. The bound lies between the two.
const RATIO: u32 = 30;

/// One component whose event `Arrived` is bound to its own `Receive` by `bindings`
/// `at_least_once` bindings.
fn spec(bindings: usize) -> String {
    let mut text = String::from(
        r"
format: ess/34
system: waiting
version: v1
domain: waiting.core
events:
  - name: waiting.core.Arrived
    fields:
      - {name: note, type: String}
  - name: waiting.core.Done
    fields:
      - {name: note, type: String}
commands:
  - name: waiting.core.Publish
    input:
      - {name: note, type: String}
    outcomes:
      - name: accepted
        emits: [waiting.core.Arrived]
        payload:
          waiting.core.Arrived: {note: input.note}
  - name: waiting.core.Receive
    input:
      - {name: note, type: String}
    outcomes:
      - name: accepted
        emits: [waiting.core.Done]
        payload:
          waiting.core.Done: {note: input.note}
components:
  - component: waiting-service
    owns:
      domains: [waiting.core]
    accepts:
      commands: [waiting.core.Publish, waiting.core.Receive]
    publishes:
      events: [waiting.core.Arrived, waiting.core.Done]
bindings:
",
    );
    for index in 0..bindings {
        let _ = write!(
            text,
            "  - id: receive-{index}\n    when: {{event: waiting.core.Arrived}}\n    \
             invoke: {{command: waiting.core.Receive}}\n    mapping:\n      note: event.note\n    \
             delivery: at_least_once\n    on_failure: drop\n"
        );
    }
    text
}

/// One component of `spec(bindings)` with `PUBLISHED` events sent on every binding and none
/// acknowledged, its timer, and the far end of its channel, held so that the sends succeed.
struct Backlog {
    ir: EssIr,
    sender: Sender,
    timer: Timer,
    _far: in_process::InProcess,
}

impl Backlog {
    fn new(bindings: usize) -> Self {
        let ir = spindle_spec::compile(&["waiting.yaml".to_owned()], &[spec(bindings)])
            .expect("the inline specification compiles");
        let router = Router::from_ir(&ir).expect("every binding is routable");
        let mut sender = Sender::new("waiting-service", router).expect("a component");
        let (near, far) = in_process::pair();
        sender.connect("waiting-service", near);
        for position in 1..=PUBLISHED {
            let mut fields = Map::new();
            fields.insert("note".to_owned(), Value::from(format!("n-{position}")));
            sender
                .publish(
                    position as u64,
                    Event {
                        name: "waiting.core.Arrived".to_owned(),
                        fields,
                    },
                    SystemTime::now(),
                )
                .expect("staged");
        }
        sender.mark_durable(PUBLISHED as u64);
        sender.flush(SystemTime::now()).expect("sent");
        assert_eq!(sender.unacknowledged(), bindings * PUBLISHED);
        let timer = Timer::new(&ir);
        Self {
            ir,
            sender,
            timer,
            _far: far,
        }
    }

    /// How long one snapshot of it took, checking that it counts every binding's envelopes.
    fn snapshot(&self, bindings: usize) -> Duration {
        let started = Instant::now();
        let snapshot =
            spindle_host::queues(&self.ir, [("waiting-service", &self.sender)], &self.timer);
        let took = started.elapsed();
        assert_eq!(snapshot.unacknowledged.len(), bindings);
        assert!(
            snapshot
                .unacknowledged
                .iter()
                .all(|waiting| waiting.envelopes == PUBLISHED),
            "every binding has {PUBLISHED} envelopes not acknowledged: {:?}",
            snapshot.unacknowledged
        );
        took
    }
}

/// D1, D8: the snapshot of a backlog grows with the envelopes in it, not with the envelopes
/// times the bindings: 100 `at_least_once` bindings with 5,000 envelopes sent and not
/// acknowledged cost less than 30 times what 10 bindings with 500 cost, fastest against fastest
/// over 60 alternate builds of each.
#[test]
fn a_snapshot_of_a_backlog_is_cheap_enough_to_build_on_every_settle() {
    let small = Backlog::new(SMALL);
    let large = Backlog::new(LARGE);
    let mut fastest = (Duration::MAX, Duration::MAX);
    for _ in 0..ROUNDS {
        fastest.0 = fastest.0.min(small.snapshot(SMALL));
        fastest.1 = fastest.1.min(large.snapshot(LARGE));
    }
    let (small_took, large_took) = fastest;
    eprintln!(
        "one snapshot of {SMALL} bindings and {} envelopes: {small_took:?}; of {LARGE} bindings \
         and {} envelopes: {large_took:?}",
        SMALL * PUBLISHED,
        LARGE * PUBLISHED
    );
    assert!(
        large_took < small_took * RATIO,
        "one snapshot of {LARGE} bindings and {} envelopes not acknowledged took {large_took:?}, \
         over {RATIO} times the {small_took:?} of {SMALL} bindings and {}",
        LARGE * PUBLISHED,
        SMALL * PUBLISHED
    );
}

fn laptop() -> Environment {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    Environment::parse(&text).expect("laptop.toml is an environment")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

/// D1, round 2: a host whose queue snapshot nobody reads builds none. A component run on its own
/// (`run --component`) calls `Host::deliver` every millisecond and hands out no reader; a run
/// without `--observe` hands its listener one made `without_queues`. A reader handed out gets a
/// current snapshot, and the host builds one after each call while that reader lives.
#[test]
fn a_host_whose_snapshot_nobody_reads_builds_none() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let loaded = spindle_spec::load(&root.join("examples/rally/ess")).expect("rally compiles");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = Arc::new(ManualClock::new());
    let mut host =
        Host::new(loaded.ir, &laptop(), clock.clone(), state.path()).expect("laptop admits rally");
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "m1", "target_score": 2})),
    )
    .expect("the match opens");
    host.start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick binding starts");
    clock.advance(Duration::from_secs(1));
    host.advance().expect("the host advances");
    host.deliver().expect("the host delivers");
    assert_eq!(
        host.queue_snapshots(),
        0,
        "no reader was handed out, so no snapshot is built"
    );

    let blind = host.reader().without_queues();
    let built = host.queue_snapshots();
    clock.advance(Duration::from_secs(1));
    host.advance().expect("the host advances");
    host.deliver().expect("the host delivers");
    assert_eq!(
        host.queue_snapshots(),
        built,
        "a reader without the queues holds no snapshot, so none is built"
    );
    assert_eq!(*blind.queues(), Queues::default());

    clock.advance(Duration::from_secs(1));
    let reader = host.reader();
    let handed = host.queue_snapshots();
    assert!(handed > built, "a reader is handed a snapshot built for it");
    assert!(
        reader
            .queues()
            .ticks
            .iter()
            .any(|tick| tick.binding == "tick" && tick.from.is_some_and(|from| from <= clock.now())),
        "the snapshot handed out is current: the tick is pending: {:?}",
        reader.queues()
    );
    host.advance().expect("the host advances");
    assert!(
        host.queue_snapshots() > handed,
        "while a reader holds the snapshot, each call publishes one"
    );

    drop(reader);
    let dropped = host.queue_snapshots();
    clock.advance(Duration::from_secs(1));
    host.advance().expect("the host advances");
    host.deliver().expect("the host delivers");
    assert_eq!(
        host.queue_snapshots(),
        dropped,
        "once the last reader of the snapshot is gone, none is built"
    );
}
