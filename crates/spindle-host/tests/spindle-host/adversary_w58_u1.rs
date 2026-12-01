//! Adversary round 1 of `story:deployed-queue-gauges` (wave 58, U1): the reading a telemetry frame
//! carries, taken through `queue_source` over a host's own reader.
//!
//! - The unit's host case drives `QueueListing::reading` with a hand-built `Queues`; its CLI case
//!   checks only that a frame carries some reading, and its control cases send the fixed reading
//!   of the setting `queue_reading`. No case reads a real host through `queue_source`, so a source
//!   that ignored its reader would pass every one of them.
//! - Holding that reader makes the host build a snapshot after every call that settles,
//!   `Host::deliver` included, which a component process calls in each turn of its loop
//!   (`POLL`, 1 ms, `crates/spindle-cli/src/component.rs`), while the frame reads one per sample
//!   period.
//!
//! Every host is in memory on a manual clock; no listener binds and no process starts.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Clock as _, Host, ManualClock, QueueListing, Queues, queue_source};
use spindle_telemetry::{BindingGauge, OutboxReading};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

fn environment(file: &str) -> Environment {
    let text = std::fs::read_to_string(root().join("examples/environments").join(file))
        .unwrap_or_else(|error| panic!("{file}: {error}"));
    Environment::parse(&text).expect("the environment parses")
}

fn rally() -> spindle_spec::EssIr {
    spindle_spec::load(&root().join("examples/rally/ess"))
        .expect("rally compiles")
        .ir
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn tick(value: u64) -> BindingGauge {
    BindingGauge {
        binding: "tick".to_owned(),
        value,
    }
}

/// D1, D3, D4 through the source a component process gives its sender: rally's `tick` is not
/// listed before its first deadline, reads 1 once the clock passed it with no call on the host,
/// and 0 (still listed) once the host ran it. A source that ignores its reader lists nothing.
#[test]
fn a_queue_source_reads_its_hosts_own_snapshot() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = Arc::new(ManualClock::new());
    let mut host = Host::new(
        rally(),
        &environment("laptop.toml"),
        clock.clone(),
        state.path(),
    )
    .expect("laptop admits rally");
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "m1", "target_score": 2})),
    )
    .expect("the match opens");
    host.start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick binding starts");
    let source = queue_source(host.reader());

    let before = source();
    assert!(
        before.pending_ticks.is_empty() && before.unacknowledged.is_empty(),
        "nothing waited yet, so nothing is listed: {before:?}"
    );

    clock.advance(Duration::from_secs(1));
    let due = source();
    assert_eq!(
        due.pending_ticks,
        [tick(1)],
        "the tick's deadline passed on the host's clock: {due:?}"
    );

    host.advance().expect("the host runs the tick");
    let ran = source();
    assert_eq!(
        ran.pending_ticks,
        [tick(0)],
        "the tick ran; listed once, it stays at 0: {ran:?}"
    );
    assert_eq!(
        ran.outbox, None,
        "an in-process host sends what it stages: {ran:?}"
    );
    assert!(
        ran.unacknowledged.is_empty(),
        "every rally event binding is at_most_once: {ran:?}"
    );
}

/// D4: an envelope staged at an instant later than the reading's clock (the clock went back) is
/// aged 0, not refused or wrapped, and the outbox is listed for its envelope.
#[test]
fn an_envelope_staged_after_the_readings_clock_is_aged_0() {
    use spindle_host::Outboxed;

    let clock = ManualClock::new();
    let snapshot = Queues {
        outboxes: vec![Outboxed {
            component: "notice-source".to_owned(),
            envelopes: 1,
            oldest: Some(clock.wall() + Duration::from_secs(5)),
        }],
        unacknowledged: Vec::new(),
        ticks: Vec::new(),
    };
    let reading = QueueListing::new().reading(&snapshot, &clock);
    assert_eq!(
        reading.outbox,
        Some(OutboxReading {
            envelopes: 1,
            oldest_age_us: None,
        })
    );
}

/// The cost D1 takes on: with a queue source held, as every component process `deploy` launches
/// holds one, an idle host builds a snapshot on each `Host::deliver`, which a component process
/// calls every millisecond, although its sender reads one per sample period (1 s by default).
/// `docs/design/observe.md` still says a component run on its own builds none. Here 1,000 idle
/// deliveries and one reading are allowed at most two snapshots.
#[test]
fn an_idle_host_with_a_queue_source_builds_a_snapshot_per_reading_not_per_delivery() {
    const DELIVERIES: u64 = 1_000;
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let mut host = Host::component(
        rally(),
        &environment("laptop-processes.toml"),
        Arc::new(ManualClock::new()),
        state.path(),
        "rally-player-west",
    )
    .expect("the player is admitted");

    let quiet = crate::allocations();
    for _ in 0..DELIVERIES {
        host.deliver().expect("an idle host delivers");
    }
    let quiet = crate::allocations() - quiet;
    assert_eq!(host.queue_snapshots(), 0, "no reader, no snapshot");

    let source = queue_source(host.reader());
    let handed = host.queue_snapshots();
    let held = crate::allocations();
    for _ in 0..DELIVERIES {
        host.deliver().expect("an idle host delivers");
    }
    let held = crate::allocations() - held;
    let reading = source();
    let built = host.queue_snapshots() - handed;
    eprintln!(
        "{DELIVERIES} idle deliveries: {quiet} allocations without a queue source, {held} with \
         one; {built} snapshots built for one reading"
    );
    assert!(
        built <= 2,
        "an idle host holding a queue source built {built} snapshots over {DELIVERIES} \
         deliveries for one reading ({reading:?}); {held} allocations against {quiet} without one"
    );
}
