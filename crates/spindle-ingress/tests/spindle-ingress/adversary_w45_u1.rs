//! Adversary cases of wave 45 unit U1 (`story:queue-families`): the queue gauges a served run's
//! `GET /__spindle/metrics` writes, read through the host's `Reader` beside the host's thread.
//!
//! The unit's own pending-tick case reads 0 after `advance` whether or not `advance` publishes a
//! snapshot (every snapshot taken inside it sees the tick open), and no case stops a binding,
//! scrapes in the aggregated series mode, or scrapes an in-process run of an `at_least_once`
//! binding.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ess_compiler::EssIr;
use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{Listener, SeriesMode, Surface};

const QUEUE_FAMILIES: [&str; 4] = [
    "spindle_outbox_envelopes",
    "spindle_outbox_oldest_age_seconds",
    "spindle_binding_unacknowledged_envelopes",
    "spindle_timer_pending_ticks",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `examples/environments/laptop.toml` with every store in memory and bindings carried
/// in-process.
fn environment() -> Environment {
    let path = root().join("examples/environments/laptop.toml");
    let text = std::fs::read_to_string(&path).expect("the environment is read");
    let text = text.replace(
        r#""store.durable" = ["sqlite", "memory"]"#,
        r#""store.durable" = ["memory"]"#,
    );
    Environment::parse(&text).expect("an environment")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}

fn rally() -> EssIr {
    spindle_spec::load(&root().join("examples/rally/ess"))
        .expect("rally compiles")
        .ir
}

/// One `Connection: close` GET: the body as text, the status 200.
fn get(address: SocketAddr, target: &str) -> String {
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    write!(
        stream,
        "GET {target} HTTP/1.1\r\nHost: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .expect("the request is written");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read beside the host's thread");
    let (head, body) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("a response without a body: {response}"));
    assert!(head.starts_with("HTTP/1.1 200"), "{head}\n{body}");
    body.to_owned()
}

/// A rally host on a `ManualClock`, its `tick` started for match `m-1`, with a listener that
/// scrapes it through the host's reader in `mode`.
struct Rally {
    host: Host,
    clock: Arc<ManualClock>,
    listener: Listener,
}

impl Rally {
    fn started(mode: SeriesMode) -> Self {
        let ir = rally();
        let surface = Surface::new(&ir, &["rally-table".to_owned()], None)
            .expect("rally-table is served")
            .observing_series(16, mode);
        let clock = Arc::new(ManualClock::new());
        let mut host =
            Host::new(ir, &environment(), clock.clone(), Path::new("")).expect("rally is admitted");
        host.start("tick", object(json!({"match_id": "m-1"})))
            .expect("the tick starts");
        let listener =
            Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
        Self {
            host,
            clock,
            listener,
        }
    }

    fn scrape(&self) -> String {
        get(self.listener.local_addr(), "/__spindle/metrics")
    }
}

fn tick(pending: u64) -> String {
    format!(
        r#"spindle_timer_pending_ticks{{component="rally-table",domain="rally.table",kind="binding",name="tick"}} {pending}"#
    )
}

fn has(text: &str, line: &str) {
    assert!(
        text.lines().any(|held| held == line),
        "no {line}:\n{}",
        queue_lines(text).join("\n")
    );
}

/// The lines of the four queue families, their `# HELP` and `# TYPE` included.
fn queue_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| QUEUE_FAMILIES.iter().any(|family| line.contains(family)))
        .collect()
}

/// D1, D4: `advance` publishes a snapshot once its ticks are completed. After one tick ran, the
/// next deadline passes on the clock with no host call; the scrape shows the tick pending. A
/// snapshot taken only inside `advance`, while its tick is open, holds no pending instant and
/// shows 0.
#[test]
fn the_tick_after_an_advance_is_shown_pending_once_its_deadline_passes() {
    let mut rally = Rally::started(SeriesMode::PerCommand);
    rally.clock.advance(Duration::from_secs(1));
    has(&rally.scrape(), &tick(1));
    rally.host.advance().expect("the tick runs");
    has(&rally.scrape(), &tick(0));
    rally.clock.advance(Duration::from_secs(1));
    has(&rally.scrape(), &tick(1));
}

/// D1, D4, D5: `stop` publishes a snapshot; the stopped binding has no tick pending and its
/// series, found non-zero before, is written at 0.
#[test]
fn a_stopped_binding_shows_no_pending_tick() {
    let mut rally = Rally::started(SeriesMode::PerCommand);
    rally.clock.advance(Duration::from_secs(1));
    has(&rally.scrape(), &tick(1));
    rally.host.stop();
    has(&rally.scrape(), &tick(0));
    rally.clock.advance(Duration::from_secs(5));
    has(&rally.scrape(), &tick(0));
}

/// D6, `story:observe-label-vocabulary`: an aggregated scrape writes the labels whose values come
/// from the specification empty, `domain` and `name` among them, as it does for every other
/// binding family; `component` and `kind` keep theirs.
#[test]
fn an_aggregated_scrape_blanks_the_specified_labels_of_a_queue_gauge() {
    let rally = Rally::started(SeriesMode::Aggregated);
    rally.clock.advance(Duration::from_secs(1));
    let text = rally.scrape();
    has(
        &text,
        r#"spindle_timer_pending_ticks{component="rally-table",domain="",kind="binding",name=""} 1"#,
    );
    assert!(
        !text.contains(r#"name="tick""#),
        "a binding id is written in an aggregated scrape:\n{}",
        queue_lines(&text).join("\n")
    );
}

/// D5, and the story's "between host calls the gauges are mostly 0": a run of every component in
/// one process whose `at_least_once` binding carried three envelopes, each run and acknowledged
/// within its command's call, has nothing waiting once the calls returned, so the scrape writes
/// the four queue families' `# HELP` and `# TYPE` lines and no sample.
#[test]
fn an_in_process_run_with_nothing_waiting_writes_no_queue_sample() {
    let ir =
        spindle_spec::load(&root().join("crates/spindle-host/tests/fixtures/adversary/notice"))
            .expect("notice compiles")
            .ir;
    let surface = Surface::new(&ir, &[], None)
        .expect("a surface of no component")
        .observing(16);
    let mut host = Host::new(
        ir,
        &environment(),
        Arc::new(ManualClock::new()),
        Path::new(""),
    )
    .expect("notice is admitted");
    host.submit("notice.sink.OpenBoard", object(json!({"board_id": "b-1"})))
        .expect("the board opens");
    for beat in ["one", "two", "three"] {
        host.submit(
            "notice.source.Post",
            object(json!({"board_id": "b-1", "beat": beat})),
        )
        .expect("Post runs and its envelope is acknowledged");
    }
    let listener = Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
    let text = get(listener.local_addr(), "/__spindle/metrics");
    let samples = queue_lines(&text)
        .into_iter()
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>();
    assert_eq!(
        samples,
        Vec::<&str>::new(),
        "{}",
        queue_lines(&text).join("\n")
    );
    assert_eq!(
        queue_lines(&text).len(),
        8,
        "each queue family writes its # HELP and # TYPE"
    );
}
