//! Adversary cases of wave 45 unit U1 (`story:queue-families`, D1, D8): the cost of the queue
//! snapshot a host builds after every publish and flush and every settle, measured on a
//! component with many `at_least_once` bindings and a backlog of envelopes not acknowledged.
//!
//! The host builds it on every call that settles, `Host::deliver` included, which a component run
//! on its own (`run --component`) calls in its polling loop whether or not anything reads the
//! snapshot.

use std::fmt::Write as _;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Map, Value};
use spindle_channel::{Event, Router, Sender, in_process};
use spindle_timer::Timer;

const BINDINGS: usize = 50;
const PUBLISHED: usize = 100;
const SNAPSHOTS: u32 = 20;
/// What one snapshot may cost: a tenth of the 1 ms a component run on its own sleeps between
/// polls (`POLL`, `crates/spindle-cli/src/component.rs`).
const BOUND: Duration = Duration::from_micros(100);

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

/// D1, D8: the snapshot of one component with 50 `at_least_once` bindings and 5,000 envelopes
/// sent and not acknowledged costs, on average over 20 builds, less than a tenth of the polling
/// interval of a component run on its own.
#[test]
fn a_snapshot_of_a_backlog_is_cheap_enough_to_build_on_every_settle() {
    let ir = spindle_spec::compile(&["waiting.yaml".to_owned()], &[spec(BINDINGS)])
        .expect("the inline specification compiles");
    let router = Router::from_ir(&ir).expect("every binding is routable");
    let mut sender = Sender::new("waiting-service", router).expect("a component");
    let (near, _far) = in_process::pair();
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
    assert_eq!(sender.unacknowledged(), BINDINGS * PUBLISHED);
    let timer = Timer::new(&ir);
    let started = Instant::now();
    for _ in 0..SNAPSHOTS {
        let snapshot = spindle_host::queues(&ir, [("waiting-service", &sender)], &timer);
        assert_eq!(snapshot.unacknowledged.len(), BINDINGS);
    }
    let each = started.elapsed() / SNAPSHOTS;
    eprintln!(
        "one snapshot of {BINDINGS} bindings and {} envelopes: {each:?}",
        BINDINGS * PUBLISHED
    );
    assert!(
        each < BOUND,
        "one snapshot of {BINDINGS} bindings and {} envelopes not acknowledged took {each:?}, \
         over {BOUND:?}",
        BINDINGS * PUBLISHED
    );
}
