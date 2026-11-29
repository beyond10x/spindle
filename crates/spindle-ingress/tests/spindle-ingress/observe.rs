//! A listener whose surface records requests (`story:ingress-request-log`): a record's
//! `duration_us` runs from the request's head read to its answer handed back to the connection,
//! measured on the listener thread, so the time a request waits for the host's thread is in it.
//!
//! The fixture `tests/fixtures/desk` declares one component, `desk`, reached over the network.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::Value;
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{AnswerSource, ExternalAnswer, Listener, Surface};

const COMPONENT: &str = "desk";

/// How long the test holds a request on its own thread before it answers it.
const HELD: Duration = Duration::from_millis(50);
/// How long the test waits for the held request to arrive.
const ARRIVAL: Duration = Duration::from_secs(10);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"observe\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"memory\"]\n",
        "\"store.ephemeral\" = [\"memory\"]\n",
        "clock = [\"system\"]\n",
        "timer = [\"tokio\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
    ))
    .expect("the in-memory environment parses")
}

/// One `Connection: close` request: the status and the body as JSON.
fn send(address: SocketAddr, method: &str, target: &str) -> (u16, Value) {
    let (status, body) = send_text(address, method, target);
    let body = serde_json::from_str(&body).unwrap_or_else(|error| panic!("{error}: {body}"));
    (status, body)
}

/// One `Connection: close` request: the status and the body as text.
fn send_text(address: SocketAddr, method: &str, target: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .expect("the request is written");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read");
    let (head, body) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("a response without a body: {response}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a response without a status: {head}"));
    (status, body.to_owned())
}

#[test]
fn a_request_held_on_the_host_thread_is_timed_with_its_wait() {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the desk surface is served")
        .observing(16);
    let view = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "study.desk.AllDesks")
        .expect("the surface serves the view")
        .path
        .clone();
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the desk: {error}"));
    let listener = Listener::bind(0, surface).expect("the listener binds");
    let address = listener.local_addr();

    let asked = thread::spawn(move || send(address, "GET", &view));
    let exchange = listener
        .next(ARRIVAL)
        .expect("the request arrives as an exchange");
    thread::sleep(HELD);
    exchange.serve(&mut host);
    let (status, body) = asked.join().expect("the request thread ends");
    assert_eq!(status, 200, "{body}");

    let (status, body) = send(address, "GET", "/no/such/route");
    assert_eq!(status, 404, "{body}");

    let (status, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{log}");
    let records = log["requests"].as_array().expect("requests");
    assert_eq!(records.len(), 2, "{log}");
    let unrouted = &records[0];
    let held = &records[1];
    assert_eq!(held["status"], 200, "{log}");
    assert_eq!(unrouted["status"], 404, "{log}");
    let micros = |record: &Value| record["duration_us"].as_u64().expect("duration_us");
    let held_for = u64::try_from(HELD.as_micros()).expect("50 ms in microseconds");
    assert!(
        micros(held) >= held_for,
        "the wait on the host thread is timed: {log}"
    );
    assert!(
        micros(unrouted) < held_for,
        "a 404 answered on the listener thread is timed there: {log}"
    );
}

/// An `Exchange` answered with `respond` is classed by the answer it was given: a refusal is
/// `refused` with its text as the reason, rows are `served`. No other test calls `respond`, so
/// `Answered::of` answering "the model" for every answer goes unnoticed without this case.
#[test]
fn a_responded_exchange_is_classed_by_its_answer() {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the desk surface is served")
        .observing(16);
    let view = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "study.desk.AllDesks")
        .expect("the surface serves the view")
        .path
        .clone();
    let listener = Listener::bind(0, surface).expect("the listener binds");
    let address = listener.local_addr();

    let refused_view = view.clone();
    let asked = thread::spawn(move || send(address, "GET", &refused_view));
    listener
        .next(ARRIVAL)
        .expect("the request arrives as an exchange")
        .respond(spindle_ingress::Answer::refusal(
            400,
            "held back by the test",
        ));
    let (status, body) = asked.join().expect("the request thread ends");
    assert_eq!(status, 400, "{body}");

    let asked = thread::spawn(move || send(address, "GET", &view));
    listener
        .next(ARRIVAL)
        .expect("the request arrives as an exchange")
        .respond(spindle_ingress::Answer {
            status: 200,
            body: Some(serde_json::json!({"rows": []})),
            headers: Vec::new(),
        });
    let (status, body) = asked.join().expect("the request thread ends");
    assert_eq!(status, 200, "{body}");

    let (status, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{log}");
    assert_eq!(log["requests"][0]["class"], "served", "{log}");
    assert_eq!(log["requests"][1]["class"], "refused", "{log}");
    assert_eq!(
        log["requests"][1]["reason"], "held back by the test",
        "{log}"
    );
    assert_eq!(log["totals"]["refused"], 1, "{log}");
}

/// A cause asked while no request is served, as a timer-fired command asks it, is counted in the
/// metrics and listed in no record: the next request served lists only what it asked itself.
#[test]
fn a_cause_asked_outside_a_request_is_counted_and_listed_in_no_later_request() {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the desk surface is served")
        .observing(16);
    let view = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "study.desk.AllDesks")
        .expect("the surface serves the view")
        .path
        .clone();
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the desk: {error}"));
    let recorder = surface.recorder().expect("the surface observes").clone();
    for _ in 0..3 {
        recorder.answered(ExternalAnswer {
            command: "study.desk.Tick".to_owned(),
            outcome: "skipped".to_owned(),
            holds: Some(false),
            source: AnswerSource::File,
        });
    }
    let listener = Listener::bind(0, surface).expect("the listener binds");
    let address = listener.local_addr();

    let asked = thread::spawn(move || send(address, "GET", &view));
    listener
        .next(ARRIVAL)
        .expect("the request arrives as an exchange")
        .serve(&mut host);
    let (status, body) = asked.join().expect("the request thread ends");
    assert_eq!(status, 200, "{body}");

    let (status, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{log}");
    assert_eq!(log["recorded"], 1, "{log}");
    assert_eq!(
        log["requests"][0]["externals"],
        serde_json::json!([]),
        "{log}"
    );

    let asked = thread::spawn(move || send_text(address, "GET", "/__spindle/metrics"));
    listener
        .next(ARRIVAL)
        .expect("the scrape arrives as an exchange")
        .serve(&mut host);
    let (status, metrics) = asked.join().expect("the scrape thread ends");
    assert_eq!(status, 200, "{metrics}");
    let sample = concat!(
        "spindle_external_causes_total",
        "{command=\"study.desk.Tick\",outcome=\"skipped\",source=\"file\"} 3"
    );
    assert!(metrics.lines().any(|line| line == sample), "{metrics}");
}

/// One `Connection: close` request carrying `body` as JSON: the status and the body as JSON.
fn send_json(address: SocketAddr, method: &str, target: &str, body: &Value) -> (u16, Value) {
    let body = body.to_string();
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read");
    let (head, answered) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("a response without a body: {response}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a response without a status: {head}"));
    let answered =
        serde_json::from_str(answered).unwrap_or_else(|error| panic!("{error}: {answered}"));
    (status, answered)
}

/// `story:binding-delivery-specified`: an event binding whose input the event does not fill
/// (`member-0042` is no `ReaderRef`, `value.count <= 8`) invokes nothing, and the request that
/// published the event lists it under `unmet` (`spindle.observe.UnmetInput`): the binding, the
/// component that accepts its command, the command and why. A request whose bindings all map
/// lists none. The fixture `tests/fixtures/library` is `spindle-channel`'s, with `lending` reached
/// over the network.
#[test]
fn an_unmet_binding_input_is_listed_in_the_request_that_published_the_event() {
    let ir = spindle_spec::load(&fixtures().join("library"))
        .expect("the library fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &["lending".to_owned()], None)
        .expect("the lending surface is served")
        .observing(16);
    let close = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "library.lending.CloseLoan")
        .expect("the surface serves CloseLoan");
    let (method, path) = (close.method.to_string().to_uppercase(), close.path.clone());
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the library: {error}"));
    let listener = Listener::bind(0, surface).expect("the listener binds");
    let address = listener.local_addr();

    for (loan, member) in [("loan-1", "m-7"), ("loan-2", "member-0042")] {
        let (method, path) = (method.clone(), path.clone());
        let body = serde_json::json!({ "loan_id": loan, "member_id": member });
        let asked = thread::spawn(move || send_json(address, &method, &path, &body));
        listener
            .next(ARRIVAL)
            .expect("the request arrives as an exchange")
            .serve(&mut host);
        let (status, answer) = asked.join().expect("the request thread ends");
        assert!((200..300).contains(&status), "{status} {answer}");
    }

    let (status, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{log}");
    let records = log["requests"].as_array().expect("requests");
    assert_eq!(records.len(), 2, "{log}");
    let (unmet, met) = (&records[0], &records[1]);
    assert_eq!(met["unmet"], serde_json::json!([]), "{log}");
    let listed = unmet["unmet"].as_array().expect("unmet is a list");
    assert_eq!(listed.len(), 1, "{log}");
    assert_eq!(listed[0]["binding"], "thank-on-close", "{log}");
    assert_eq!(listed[0]["component"], "notices", "{log}");
    assert_eq!(listed[0]["command"], "library.notices.SendThanks", "{log}");
    let reason = listed[0]["reason"].as_str().expect("a reason");
    assert!(reason.contains("the input reader_id is unmet"), "{reason}");
}

/// `story:refusal-reason-bounded`, for an unmet input as for a record's reason
/// (`spindle.observe.UnmetInput.reason`): the value that did not map is never recorded, and the
/// reason is at most 512 bytes. A member id of 800 KB is no `ReaderRef`; the record's unmet
/// input names the input and the newtype, holds `…` where the value was, and nothing of it.
#[test]
fn an_unmet_inputs_reason_records_no_value_and_is_bounded() {
    let ir = spindle_spec::load(&fixtures().join("library"))
        .expect("the library fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &["lending".to_owned()], None)
        .expect("the lending surface is served")
        .observing(16);
    let close = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "library.lending.CloseLoan")
        .expect("the surface serves CloseLoan");
    let (method, path) = (close.method.to_string().to_uppercase(), close.path.clone());
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the library: {error}"));
    let listener = Listener::bind(0, surface).expect("the listener binds");
    let address = listener.local_addr();

    for (loan, member) in [
        ("loan-1", "member-0042".to_owned()),
        ("loan-2", format!("m{}", "q".repeat(800_000))),
    ] {
        let (method, path) = (method.clone(), path.clone());
        let body = serde_json::json!({ "loan_id": loan, "member_id": member });
        let asked = thread::spawn(move || send_json(address, &method, &path, &body));
        listener
            .next(ARRIVAL)
            .expect("the request arrives as an exchange")
            .serve(&mut host);
        let (status, answer) = asked.join().expect("the request thread ends");
        assert!((200..300).contains(&status), "{status} {answer}");
    }

    let (status, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{log}");
    let records = log["requests"].as_array().expect("requests");
    assert_eq!(records.len(), 2, "{log}");
    for (record, value) in records.iter().zip(["qqq", "member-0042"]) {
        let listed = record["unmet"].as_array().expect("unmet is a list");
        assert_eq!(listed.len(), 1, "{log}");
        let reason = listed[0]["reason"].as_str().expect("a reason");
        assert!(reason.len() <= 512, "{} bytes: {reason}", reason.len());
        assert!(
            reason.contains("the input reader_id is unmet"),
            "the input is named: {reason}"
        );
        assert!(
            reason.contains("library.notices.ReaderRef"),
            "the newtype is named: {reason}"
        );
        assert!(reason.contains('…'), "the value is elided: {reason}");
        assert!(
            !reason.contains(value),
            "no part of the value {value:?} is recorded: {reason}"
        );
    }
}

/// The desk surface, observed, and a host for it on memory stores, with the listener bound.
fn served_desk() -> (Listener, Host, Surface, tempfile::TempDir) {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the desk surface is served")
        .observing(16);
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the desk: {error}"));
    let listener = Listener::bind(0, surface.clone()).expect("the listener binds");
    (listener, host, surface, state)
}

/// `GET /__spindle/metrics`, served on `host` as one exchange.
fn scraped(listener: &Listener, host: &mut Host, address: SocketAddr) -> String {
    let asked = thread::spawn(move || send_text(address, "GET", "/__spindle/metrics"));
    listener
        .next(ARRIVAL)
        .expect("the scrape arrives as an exchange")
        .serve(host);
    let (status, metrics) = asked.join().expect("the scrape thread ends");
    assert_eq!(status, 200, "{metrics}");
    metrics
}

/// `story:metrics-observed-series`: a view read held over 1 s on the host's thread shows in the
/// `+Inf` and `le="1"` difference of its own route's duration series, and in no other.
#[test]
fn a_slow_view_read_shows_in_its_route_duration_series_only() {
    let (listener, mut host, surface, _state) = served_desk();
    let view = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "study.desk.AllDesks")
        .expect("the surface serves the view")
        .path
        .clone();
    let address = listener.local_addr();
    let slow = view.clone();
    let asked = thread::spawn(move || send(address, "GET", &slow));
    let exchange = listener
        .next(ARRIVAL)
        .expect("the request arrives as an exchange");
    thread::sleep(Duration::from_millis(1_100));
    exchange.serve(&mut host);
    let (status, body) = asked.join().expect("the request thread ends");
    assert_eq!(status, 200, "{body}");
    let (status, body) = send(address, "GET", "/no/such/route");
    assert_eq!(status, 404, "{body}");

    let metrics = scraped(&listener, &mut host, address);
    // story:request-histogram-operation-labels: a routed series names its operation, an
    // unrouted one nothing.
    let bucket = |route: &str, le: &str| {
        let named = if route.is_empty() {
            "domain=\"\",kind=\"\",name=\"\""
        } else {
            "domain=\"study.desk\",kind=\"view\",name=\"study.desk.AllDesks\""
        };
        format!(
            "spindle_http_request_duration_seconds_bucket{{method=\"GET\",route=\"{route}\",{named},le=\"{le}\"}}"
        )
    };
    let value = |series: String| {
        metrics
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{series} ")))
            .unwrap_or_else(|| panic!("no {series}:\n{metrics}"))
            .to_owned()
    };
    assert_eq!(value(bucket(&view, "1")), "0", "{metrics}");
    assert_eq!(value(bucket(&view, "+Inf")), "1", "{metrics}");
    assert_eq!(value(bucket("", "1")), "1", "{metrics}");
    assert_eq!(value(bucket("", "+Inf")), "1", "{metrics}");
}

/// story:view-read-families: a view read through the surface is written in the three view
/// families, labelled with the component, the view's domain, `kind="view"` and its name: one
/// answered read, one timed read, and the rows it returned.
#[test]
fn a_view_read_is_written_in_the_view_families() {
    let (listener, mut host, surface, _state) = served_desk();
    for desk in ["d1", "d2"] {
        let mut input = serde_json::Map::new();
        input.insert("desk_id".to_owned(), Value::from(desk));
        input.insert("holder".to_owned(), Value::from("Ada"));
        host.submit("study.desk.OpenDesk", input)
            .unwrap_or_else(|error| panic!("{desk} opens: {error}"));
    }
    let view = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "study.desk.AllDesks")
        .expect("the surface serves the view")
        .path
        .clone();
    let address = listener.local_addr();
    let asked = thread::spawn(move || send(address, "GET", &view));
    listener
        .next(ARRIVAL)
        .expect("the view read arrives as an exchange")
        .serve(&mut host);
    let (status, body) = asked.join().expect("the request thread ends");
    assert_eq!(status, 200, "{body}");

    let metrics = scraped(&listener, &mut host, address);
    let labels = format!(
        "component=\"{COMPONENT}\",domain=\"study.desk\",kind=\"view\",name=\"study.desk.AllDesks\""
    );
    for line in [
        format!("spindle_view_reads_total{{{labels},result=\"answered\"}} 1"),
        format!("spindle_view_read_duration_seconds_count{{{labels}}} 1"),
        format!("spindle_view_rows_returned_total{{{labels}}} 2"),
    ] {
        assert!(
            metrics.lines().any(|held| held == line),
            "no {line}:\n{metrics}"
        );
    }
    assert!(
        !metrics.contains("result=\"refused\""),
        "no read was refused:\n{metrics}"
    );
    for (family, kind) in [
        ("spindle_view_reads_total", "counter"),
        ("spindle_view_read_duration_seconds", "histogram"),
        ("spindle_view_rows_returned_total", "counter"),
    ] {
        let typed = format!("# TYPE {family} {kind}");
        assert!(
            metrics.lines().any(|line| line == typed),
            "no {typed}:\n{metrics}"
        );
    }
}

/// `story:metrics-observed-series`: a gauge reports how long the last metrics scrape took.
#[test]
fn the_last_scrape_duration_is_a_gauge() {
    let (listener, mut host, _surface, _state) = served_desk();
    let address = listener.local_addr();
    let _ = scraped(&listener, &mut host, address);
    let metrics = scraped(&listener, &mut host, address);
    assert!(
        metrics
            .lines()
            .any(|line| line == "# TYPE spindle_metrics_scrape_duration_seconds gauge"),
        "{metrics}"
    );
    let seconds = metrics
        .lines()
        .find_map(|line| line.strip_prefix("spindle_metrics_scrape_duration_seconds "))
        .unwrap_or_else(|| panic!("no scrape duration:\n{metrics}"));
    let seconds: f64 = seconds.parse().expect("a number of seconds");
    assert!((0.0..10.0).contains(&seconds), "{seconds}");
}

/// `story:admission-durations`: a host opened through `Host::new`, which times no admission,
/// has the admission gauge described and writes no sample of it.
#[test]
fn a_host_that_timed_no_admission_writes_no_admission_sample() {
    let (listener, mut host, _surface, _state) = served_desk();
    let address = listener.local_addr();
    let metrics = scraped(&listener, &mut host, address);
    assert!(
        metrics
            .lines()
            .any(|line| line == "# TYPE spindle_admission_duration_seconds gauge"),
        "{metrics}"
    );
    let written = metrics
        .lines()
        .filter(|line| line.starts_with("spindle_admission_duration_seconds"))
        .collect::<Vec<_>>();
    assert!(written.is_empty(), "{written:?}");
}

/// Every sample line of the request histogram in `metrics` whose labels start with
/// `method="<method>",route="<route>",`: its `_bucket`, `_sum` and `_count` lines.
fn duration_lines<'a>(metrics: &'a str, method: &str, route: &str) -> Vec<&'a str> {
    let opened = format!("{{method=\"{method}\",route=\"{route}\",");
    metrics
        .lines()
        .filter(|line| {
            line.strip_prefix("spindle_http_request_duration_seconds")
                .and_then(|rest| rest.split_once('{'))
                .is_some_and(|(suffix, _)| ["_bucket", "_sum", "_count"].contains(&suffix))
                && line.contains(&opened)
        })
        .collect()
}

/// Asserts that each of `lines`, 15 of them (13 buckets, the sum and the count), carries `labels`
/// right after its method and route, and that the count is `count`.
fn assert_labelled(metrics: &str, lines: &[&str], method_route: &str, labels: &str, count: u64) {
    assert_eq!(lines.len(), 15, "{method_route}:\n{metrics}");
    for line in lines {
        assert!(
            line.contains(&format!("{{{method_route},{labels}")),
            "{line} carries {labels}"
        );
    }
    let counted =
        format!("spindle_http_request_duration_seconds_count{{{method_route},{labels}}} {count}");
    assert!(
        lines.contains(&counted.as_str()),
        "no {counted}:\n{metrics}"
    );
}

/// `story:request-histogram-operation-labels`: each sample of a request that routed to a command
/// or a view carries the `domain`, `kind` and `name` of what it routed to, after its `method` and
/// `route`.
#[test]
fn the_request_histogram_names_the_routed_operation() {
    let (listener, mut host, surface, _state) = served_desk();
    let address = listener.local_addr();
    let route = |name: &str| {
        surface
            .routes()
            .iter()
            .find(|route| route.operation.name() == name)
            .unwrap_or_else(|| panic!("the surface serves {name}"))
            .clone()
    };
    let view = route("study.desk.AllDesks");
    let open = route("study.desk.OpenDesk");
    let open_method = open.method.to_string().to_uppercase();
    let open_path = open.path.replace("{desk_id}", "d1");
    let mut body = serde_json::json!({ "holder": "Ada" });
    if !open.path.contains("{desk_id}") {
        body["desk_id"] = serde_json::json!("d1");
    }

    let view_path = view.path.clone();
    let asked = thread::spawn(move || send(address, "GET", &view_path));
    listener
        .next(ARRIVAL)
        .expect("the view read arrives as an exchange")
        .serve(&mut host);
    let (status, answer) = asked.join().expect("the request thread ends");
    assert_eq!(status, 200, "{answer}");
    let method = open_method.clone();
    let asked = thread::spawn(move || send_json(address, &method, &open_path, &body));
    listener
        .next(ARRIVAL)
        .expect("the command arrives as an exchange")
        .serve(&mut host);
    let (status, answer) = asked.join().expect("the request thread ends");
    assert!((200..300).contains(&status), "{status} {answer}");

    let metrics = scraped(&listener, &mut host, address);
    assert_labelled(
        &metrics,
        &duration_lines(&metrics, "GET", &view.path),
        &format!("method=\"GET\",route=\"{}\"", view.path),
        "domain=\"study.desk\",kind=\"view\",name=\"study.desk.AllDesks\"",
        1,
    );
    assert_labelled(
        &metrics,
        &duration_lines(&metrics, &open_method, &open.path),
        &format!("method=\"{open_method}\",route=\"{}\"", open.path),
        "domain=\"study.desk\",kind=\"command\",name=\"study.desk.OpenDesk\"",
        1,
    );
}

/// `story:request-histogram-operation-labels`: a request to no route is counted with an empty
/// `domain`, `kind` and `name`.
#[test]
fn an_unrouted_request_has_an_empty_name() {
    let (listener, mut host, _surface, _state) = served_desk();
    let address = listener.local_addr();
    let (status, body) = send(address, "GET", "/no/such/route");
    assert_eq!(status, 404, "{body}");

    let metrics = scraped(&listener, &mut host, address);
    assert_labelled(
        &metrics,
        &duration_lines(&metrics, "GET", ""),
        "method=\"GET\",route=\"\"",
        "domain=\"\",kind=\"\",name=\"\"",
        1,
    );
}

/// `story:request-histogram-operation-labels`: a request to the console is counted with its kind
/// `console` and an empty `domain` and `name`, since it names nothing of the model.
#[test]
fn a_console_request_has_an_empty_name() {
    let ledger = Ledger::new();
    let (status, model) = send(ledger.address, "GET", "/api/model");
    assert_eq!(status, 200, "{model}");

    let metrics = ledger.metrics();
    assert_labelled(
        &metrics,
        &duration_lines(&metrics, "GET", "/api/model"),
        "method=\"GET\",route=\"/api/model\"",
        "domain=\"\",kind=\"console\",name=\"\"",
        1,
    );
}

/// `story:request-histogram-operation-labels`: the number of families the `MetricLabel`
/// description says are specified with the vocabulary, read from the generated schema, is the
/// number of families `ess/fixtures/observe/metrics/families.json` lists.
#[test]
fn the_model_counts_the_families_it_specifies() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| -> Value {
        let path = root.join(path);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let schema =
        read("ess/generated/jsonschema/schema/types/spindle.observe.MetricLabel.schema.json");
    let description = schema["$defs"]["spindle.observe.MetricLabel"]["description"]
        .as_str()
        .expect("MetricLabel has a description");
    let said = description
        .split_once(" families specified with the vocabulary")
        .and_then(|(before, _)| before.rsplit(' ').next())
        .and_then(|count| count.parse::<usize>().ok())
        .unwrap_or_else(|| {
            panic!("the description says how many families it specifies: {description}")
        });
    let listed = read("ess/fixtures/observe/metrics/families.json")["families"]
        .as_array()
        .expect("a list of families")
        .len();
    assert_eq!(said, listed, "{description}");
}

/// The most bytes a refused command's record adds to the request log, its reason included
/// (`spindle.observe.RequestRecord.reason`: at most 512 bytes).
const REFUSED_RECORD_MOST: usize = 1_024;

/// `story:refusal-reason-bounded`: a command refused for a mistyped field of 800 KB adds one
/// bounded record to the log; its reason names the field and the type it expected, and holds no
/// byte of the value sent.
#[test]
fn a_refused_value_is_never_recorded_and_the_reason_is_bounded() {
    let (listener, mut host, surface, _state) = served_desk();
    let open = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "study.desk.OpenDesk")
        .expect("the surface serves OpenDesk");
    let method = open.method.to_string().to_uppercase();
    let carried = open.path.contains("{desk_id}");
    let path = open.path.replace("{desk_id}", "d1");
    let address = listener.local_addr();
    let (status, empty) = send_text(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{empty}");

    let sent = "Zq".repeat(400_000);
    let mut body = serde_json::json!({ "holder": [sent] });
    if !carried {
        body["desk_id"] = serde_json::json!("d1");
    }
    let asked = thread::spawn(move || send_json(address, &method, &path, &body));
    listener
        .next(ARRIVAL)
        .expect("the command arrives as an exchange")
        .serve(&mut host);
    let (status, answer) = asked.join().expect("the request thread ends");
    assert_eq!(status, 400, "{answer}");

    let (status, log) = send_text(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200);
    let grown = log.len() - empty.len();
    assert!(
        grown <= REFUSED_RECORD_MOST,
        "one refused record grew the log by {grown} bytes"
    );
    let log: Value = serde_json::from_str(&log).expect("the log is JSON");
    let record = &log["requests"][0];
    assert_eq!(record["class"], "refused", "{record}");
    let reason = record["reason"].as_str().expect("a reason");
    assert!(reason.len() <= 512, "{} bytes: {reason}", reason.len());
    assert!(reason.contains("`holder`"), "the field is named: {reason}");
    assert!(reason.contains("String"), "the type is named: {reason}");
    assert!(!reason.contains('Z') && !reason.contains('q'), "{reason}");
}

/// The most bytes of a record's path (`spindle.observe.RequestRecord.path`).
const PATH_MOST: usize = 2_048;

/// `spindle.observe.RequestRecord.path`: a request for a path of 60,000 bytes that no route
/// serves adds one record whose path is its first bytes, cut to 2,048 with `…`, so a full ring
/// of 10,000 such records holds about 20 MiB of paths rather than 600 MiB. Of a path of more
/// segments only the first is kept (`story:private-local-state`).
#[test]
fn a_long_unrouted_path_is_recorded_cut_to_its_bound() {
    let (listener, _host, _surface, _state) = served_desk();
    let address = listener.local_addr();
    let path = format!("/{}", "p".repeat(60_000));
    let (status, body) = send_text(address, "GET", &path);
    assert_eq!(status, 404, "{}", &body[..body.len().min(200)]);

    let (status, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(status, 200, "{log}");
    let record = &log["requests"][0];
    assert_eq!(record["status"], 404);
    let kept = record["path"].as_str().expect("a path");
    assert!(kept.len() <= PATH_MOST, "{} bytes", kept.len());
    assert!(kept.ends_with('…'), "the cut is marked: {kept}");
    assert!(
        path.starts_with(kept.trim_end_matches('…')),
        "the path's first bytes are kept"
    );
    assert!(kept.len() > PATH_MOST - 8, "{} bytes", kept.len());
    let (status, short) = send(address, "GET", "/no/such/route");
    assert_eq!(status, 404, "{short}");
    let (_, log) = send(address, "GET", "/__spindle/requests");
    assert_eq!(log["requests"][0]["path"], "/no/…", "{log}");
}

/// The command `refused-bound`'s till accepts over the network.
const POST: &str = "ledger.till.Post";
/// The command `apply-posted` invokes on the balance for each posted entry.
const APPLY: &str = "ledger.balance.Apply";

/// `story:refused-bound-command-recorded`: the fixture `tests/fixtures/refused-bound`. The till's
/// `Post`, reached over the network, publishes `Posted`, which the binding `apply-posted` carries
/// to the balance's `Apply`. `Apply` refuses an entry of 0 as `unchanged`, declaring
/// `ledger.balance.Unchanged` with the entry's id; it applies any other amount, and the kernel
/// rejects one over 1000, which would break the change's invariant. Served observing, with the
/// console, every read answered through the host's reader as `run --observe` answers it.
struct Ledger {
    host: Host,
    listener: Listener,
    address: SocketAddr,
    method: String,
    path: String,
    _state: tempfile::TempDir,
}

impl Ledger {
    fn new() -> Self {
        let ir = spindle_spec::load(&fixtures().join("refused-bound"))
            .expect("the refused-bound fixture compiles")
            .ir;
        let surface = Surface::new(&ir, &["till".to_owned()], None)
            .expect("the till surface is served")
            .with_console(spindle_ingress::HTTP_LOOPBACK)
            .expect("the console is served")
            .observing(16);
        let post = surface
            .routes()
            .iter()
            .find(|route| route.operation.name() == POST)
            .expect("the surface serves Post");
        let (method, path) = (post.method.to_string().to_uppercase(), post.path.clone());
        let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
        let host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
            .unwrap_or_else(|error| panic!("the host admits the ledger: {error}"));
        let listener =
            Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
        let address = listener.local_addr();
        Self {
            host,
            listener,
            address,
            method,
            path,
            _state: state,
        }
    }

    /// Posts `amount` as the entry `entry`, one request served on the host; its status must be
    /// served, whatever the binding's command did.
    fn post(&mut self, entry: &str, amount: i64) {
        let (address, method, path) = (self.address, self.method.clone(), self.path.clone());
        let body = serde_json::json!({ "entry_id": entry, "amount": amount });
        let asked = thread::spawn(move || send_json(address, &method, &path, &body));
        self.listener
            .next(ARRIVAL)
            .expect("the request arrives as an exchange")
            .serve(&mut self.host);
        let (status, answer) = asked.join().expect("the request thread ends");
        assert!((200..300).contains(&status), "{status} {answer}");
    }

    /// The request log.
    fn log(&self) -> Value {
        let (status, log) = send(self.address, "GET", "/__spindle/requests");
        assert_eq!(status, 200, "{log}");
        log
    }

    /// The `refused_bound` list of the newest record.
    fn refused_bound(&self) -> Value {
        let log = self.log();
        log["requests"][0]["refused_bound"].clone()
    }

    /// The metrics, as text.
    fn metrics(&self) -> String {
        let (status, metrics) = send_text(self.address, "GET", "/__spindle/metrics");
        assert_eq!(status, 200, "{metrics}");
        metrics
    }
}

#[test]
fn a_refused_bound_command_is_listed_with_its_cause() {
    let mut ledger = Ledger::new();
    ledger.post("entry-1", 0);

    assert_eq!(
        ledger.refused_bound(),
        serde_json::json!([{
            "binding": "apply-posted",
            "component": "balance",
            "command": APPLY,
            "caused_by": POST,
            "outcome": "unchanged",
            "error": "ledger.balance.Unchanged",
            "attempts": 1,
        }])
    );
    let (status, mut events) = send(ledger.address, "GET", "/api/events");
    assert_eq!(status, 200, "{events}");
    // Each record carries its command's time on the system clock (`story:served-clock-steps`).
    for record in events["events"].as_array_mut().into_iter().flatten() {
        let at = record
            .as_object_mut()
            .and_then(|record| record.remove("at"));
        assert!(at.as_ref().is_some_and(Value::is_string), "{at:?}");
    }
    assert_eq!(
        events["events"],
        serde_json::json!([{
            "component": "till",
            "command": POST,
            "event": "ledger.till.Posted",
            "payload": {"entry_id": "entry-1", "amount": 0},
        }]),
        "the event log lists the events the run committed and nothing of the refused Apply"
    );
}

#[test]
fn a_bound_command_that_runs_adds_no_refusal_entry() {
    let mut ledger = Ledger::new();
    ledger.post("entry-1", 10);

    assert_eq!(ledger.refused_bound(), serde_json::json!([]));
    let (status, events) = send(ledger.address, "GET", "/api/events");
    assert_eq!(status, 200, "{events}");
    let commands = events["events"]
        .as_array()
        .expect("events")
        .iter()
        .map(|event| event["command"].clone())
        .collect::<Vec<_>>();
    assert_eq!(commands, [POST, APPLY], "{events}");
}

#[test]
fn a_refused_bound_command_records_no_error_field_value() {
    let mut ledger = Ledger::new();
    let value = "entry-7f3a9c";
    ledger.post(value, 0);

    let listed = ledger.refused_bound();
    let entry = &listed[0];
    assert_eq!(entry["outcome"], "unchanged", "{listed}");
    assert_eq!(entry["error"], "ledger.balance.Unchanged", "{listed}");
    let mut members = entry
        .as_object()
        .expect("an entry is an object")
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    members.sort();
    assert_eq!(
        members,
        [
            "attempts",
            "binding",
            "caused_by",
            "command",
            "component",
            "error",
            "outcome"
        ],
        "{listed}"
    );
    assert!(
        !listed.to_string().contains(value),
        "the error's field value {value:?} is not recorded: {listed}"
    );
}

#[test]
fn a_refused_bound_command_is_counted_in_the_metrics() {
    let mut ledger = Ledger::new();
    let family = "spindle_bound_refusals_total";
    ledger.post("entry-1", 10);
    let metrics = ledger.metrics();
    assert!(
        metrics
            .lines()
            .any(|line| line == format!("# TYPE {family} counter")),
        "{metrics}"
    );
    assert!(
        !metrics
            .lines()
            .any(|line| line.starts_with(&format!("{family}{{"))),
        "no series before a refusal: {metrics}"
    );

    ledger.post("entry-2", 0);
    ledger.post("entry-3", 5000);
    let metrics = ledger.metrics();
    let series = metrics
        .lines()
        .filter(|line| line.starts_with(&format!("{family}{{")))
        .collect::<Vec<_>>();
    assert_eq!(
        series,
        [
            format!(
                "{family}{{binding=\"apply-posted\",command=\"{APPLY}\",refusal=\"broken_invariant\"}} 1"
            ),
            format!(
                "{family}{{binding=\"apply-posted\",command=\"{APPLY}\",refusal=\"unchanged\"}} 1"
            ),
        ],
        "{metrics}"
    );
}

#[test]
fn a_rejected_bound_command_is_listed_with_its_kind() {
    let mut ledger = Ledger::new();
    ledger.post("entry-1", 5000);

    assert_eq!(
        ledger.refused_bound(),
        serde_json::json!([{
            "binding": "apply-posted",
            "component": "balance",
            "command": APPLY,
            "caused_by": POST,
            "kind": "broken_invariant",
            "attempts": 1,
        }])
    );
}

#[test]
fn the_request_log_stays_version_1() {
    let mut ledger = Ledger::new();
    ledger.post("entry-1", 0);

    let log = ledger.log();
    assert_eq!(log["format"], "spindle-requests/1", "{log}");
    assert_eq!(
        log["requests"][0]["refused_bound"].as_array().map(Vec::len),
        Some(1),
        "{log}"
    );
}
