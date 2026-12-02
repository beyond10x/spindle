//! Adversary cases of wave 60, unit 1 (`story:request-span-tree`): what `run --observe
//! --observe-traces` answers where its own cases do not look. Every trace read here is checked
//! against the `spindle.observe.Trace` schema and `super::trace_nouns::problems`.
//!
//! Fixtures: `tests/fixtures/adversary-w60-u1-loop`, a served ping whose event pings again without
//! end, so one request runs to the host's delivery limit and its trace passes the bound of 256
//! spans; `tests/fixtures/adversary-w60-u1-escalate`, a binding whose refused command escalates
//! into an event a second binding carries back to the desk; `tests/fixtures/adversary-w60-u1-cross-emit`,
//! the cascade-retry fixture whose `Take` also emits an event of the audit domain;
//! `adversary-w60-u1-memory.toml`, the
//! laptop environment with memory stores only, so the loop's ten thousand commands commit no file.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use ess_compiler::EssIr;
use serde_json::{Value, json};
use spindle_observe_api::Trace;

use super::observe::{Served, exchange, refused, root, route, samples, serve, text};
use super::trace_nouns::problems;

const RALLY: &str = "examples/rally/ess";
const RETRY: &str = "crates/spindle-cli/tests/fixtures/adversary-served-cascade-retry";
const LOOP: &str = "crates/spindle-cli/tests/fixtures/adversary-w60-u1-loop";
const ESCALATE: &str = "crates/spindle-cli/tests/fixtures/adversary-w60-u1-escalate";
const CROSS_EMIT: &str = "crates/spindle-cli/tests/fixtures/adversary-w60-u1-cross-emit";
const MEMORY: &str = "crates/spindle-cli/tests/fixtures/adversary-w60-u1-memory.toml";
const TRACE_SCHEMA: &str =
    "ess/generated/jsonschema/schema/types/spindle.observe.Trace.schema.json";
const LOG_SCHEMA: &str =
    "ess/generated/jsonschema/schema/types/spindle.observe.RequestLog.schema.json";

const TABLE: &str = "rally-table";
const OPEN: &str = "rally.table.OpenMatch";
const STATE: &str = "rally.table.MatchState";

/// The most spans a trace keeps, its root included (`spindle_telemetry::spans::SPANS_MOST`).
const SPANS_MOST: usize = 256;

/// How long `run` may take to print where it listens, and one answer to arrive.
const STARTUP: Duration = Duration::from_secs(30);
const ANSWER: Duration = Duration::from_secs(30);

fn traced(spec: &str, arguments: &[&str]) -> Served {
    let mut all = vec!["--observe", "--observe-traces"];
    all.extend_from_slice(arguments);
    serve(spec, &all)
}

fn ir(spec: &str) -> EssIr {
    spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir
}

fn validator(path: &str) -> jsonschema::Validator {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join(path)).expect("the schema is read"),
    )
    .expect("the schema is JSON");
    jsonschema::draft202012::new(&schema).expect("the schema compiles")
}

/// `trace` passes the `spindle.observe.Trace` schema and `problems`.
fn checked(trace: &Value, ir: &EssIr) {
    let errors: Vec<String> = validator(TRACE_SCHEMA)
        .iter_errors(trace)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{errors:?}: {trace}");
    let typed: Trace =
        serde_json::from_value(trace.clone()).unwrap_or_else(|error| panic!("{error}: {trace}"));
    assert_eq!(problems(&typed, ir), Vec::<String>::new(), "{trace:#}");
}

fn records(address: SocketAddr) -> Vec<Value> {
    let (status, log) = exchange(address, "GET", "/__spindle/requests", None);
    assert_eq!(status, 200, "{log}");
    let errors: Vec<String> = validator(LOG_SCHEMA)
        .iter_errors(&log)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(
        errors.is_empty(),
        "the traced log reads as its type: {errors:?}"
    );
    log["requests"].as_array().expect("requests").clone()
}

fn newest(address: SocketAddr) -> Value {
    records(address).first().cloned().expect("a record")
}

/// The trace `record` names, answered `200` and checked.
fn trace_of(address: SocketAddr, record: &Value, ir: &EssIr) -> Value {
    let id = record["trace_id"]
        .as_str()
        .unwrap_or_else(|| panic!("the record names its trace: {record}"));
    let (status, trace) = exchange(address, "GET", &format!("/__spindle/traces/{id}"), None);
    assert_eq!(status, 200, "{record}: {trace}");
    checked(&trace, ir);
    trace
}

fn spans(trace: &Value) -> &Vec<Value> {
    trace["spans"].as_array().expect("spans")
}

fn word<'a>(span: &'a Value, field: &str) -> Option<&'a str> {
    span[field].as_str()
}

fn at(span: &Value, level: &str) -> bool {
    word(span, "level") == Some(level)
}

/// The one span at `level` named `name`.
fn named<'a>(trace: &'a Value, level: &str, name: &str) -> &'a Value {
    let found: Vec<&Value> = spans(trace)
        .iter()
        .filter(|span| at(span, level) && word(span, "name") == Some(name))
        .collect();
    let [found] = found.as_slice() else {
        panic!("one {level} span {name}: {trace:#}");
    };
    found
}

fn children<'a>(trace: &'a Value, parent: &Value) -> Vec<&'a Value> {
    let id = word(parent, "span_id");
    spans(trace)
        .iter()
        .filter(|span| id.is_some() && word(span, "parent_span_id") == id)
        .collect()
}

/// The sum of every `_count` sample of the histogram `family`, or every sample of the counter
/// `family` whose series contains `with`.
fn total(address: SocketAddr, family: &str, with: &str) -> f64 {
    let (status, _, body) = text(address, "GET", "/__spindle/metrics");
    assert_eq!(status, 200, "{body}");
    samples(&body)
        .into_iter()
        .filter(|(series, _)| {
            (series.starts_with(&format!("{family}_count{{"))
                || series.starts_with(&format!("{family}{{")))
                && series.contains(with)
        })
        .map(|(_, value)| value)
        .sum()
}

/// Calls `operation` of `component` in `spec`, each path variable taken from `body` and the rest
/// sent as the body.
fn call(
    address: SocketAddr,
    spec: &str,
    component: &str,
    operation: &str,
    body: &Value,
) -> (u16, Value) {
    let (method, template) = route(spec, component, operation);
    let fields = body.as_object().expect("an object");
    let path = fields
        .iter()
        .fold(template.clone(), |path, (field, value)| {
            path.replace(
                &format!("{{{field}}}"),
                value.as_str().unwrap_or(&value.to_string()),
            )
        });
    let carried: serde_json::Map<String, Value> = fields
        .iter()
        .filter(|(field, _)| !template.contains(&format!("{{{field}}}")))
        .map(|(field, value)| (field.clone(), value.clone()))
        .collect();
    let body = (method != "GET").then_some(Value::Object(carried));
    exchange(address, &method, &path, body.as_ref())
}

/// A served `run` on `spec` with the memory environment and no `--state`; stopped when dropped.
struct Running {
    child: Child,
    address: SocketAddr,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn in_memory(spec: &str, arguments: &[&str]) -> Running {
    let mut child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .current_dir(root())
        .args(["run", spec, "--environment", MEMORY])
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("b10x-spindle starts");
    let stdout = child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver.recv_timeout(STARTUP).unwrap_or_else(|error| {
        let _ = child.kill();
        let _ = child.wait();
        panic!("run printed no line within {STARTUP:?}: {error}")
    });
    let ready: Value = serde_json::from_str(&line)
        .unwrap_or_else(|error| panic!("run's first line {line:?} is not JSON: {error}"));
    let address = ready["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("run's first line names no address: {ready}"));
    Running { child, address }
}

/// One exchange without a body: the status and the header lines, names lowercased.
fn headers(address: SocketAddr, method: &str, path: &str) -> (u16, Vec<(String, String)>) {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .expect("the answer is read before the timeout");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let head = answer.split("\r\n\r\n").next().unwrap_or_default();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    (status, headers)
}

/// A request whose bindings run to the delivery limit opens far more than 256 spans: the trace
/// keeps exactly 256, root included, passes the schema and every rule, and its `dropped_spans` is
/// every span opened past them. Every command, store sample and delivery of the request opened
/// one span (each one observation of its family, D1 A), so the kept spans under the root and
/// `dropped_spans` add up to the rise of those counts (D5 A, D6 A).
#[test]
fn a_runaway_request_keeps_256_spans_and_counts_every_other() {
    let running = in_memory(LOOP, &["--observe", "--observe-traces"]);
    let address = running.address;
    // The bindings' own `delivered` count is not used: the envelope the limit stops is received,
    // and so counted delivered, and then discarded without a run (`endpoint.rs`, `Receiver::
    // receive`; `host.rs`, `settle_here`). Each delivery that ran is one bound command, every
    // command but the routed one.
    let families = [
        ("spindle_command_duration_seconds", ""),
        ("spindle_store_read_duration_seconds", ""),
        ("spindle_store_append_duration_seconds", ""),
    ];
    let before: Vec<f64> = families
        .iter()
        .map(|(family, with)| total(address, family, with))
        .collect();
    let (status, answer) = call(
        address,
        LOOP,
        "echo",
        "echo.ping.Ping",
        &json!({"ping_id": "p1"}),
    );
    assert!(
        status >= 500,
        "the run stops at the delivery limit: {status} {answer}"
    );
    let rose: Vec<f64> = families
        .iter()
        .zip(&before)
        .map(|((family, with), before)| total(address, family, with) - before)
        .collect();
    let trace = trace_of(address, &newest(address), &ir(LOOP));
    assert_eq!(
        spans(&trace).len(),
        SPANS_MOST,
        "the first 256 spans are kept"
    );
    let dropped = trace["dropped_spans"].as_u64().unwrap_or_else(|| {
        panic!(
            "a cut trace names what it dropped: {}",
            trace["dropped_spans"]
        )
    });
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rose: Vec<u64> = rose.iter().map(|rose| rose.round() as u64).collect();
    let commands = rose[0];
    assert!(commands > 10_000, "the request ran to the limit: {rose:?}");
    let opened = commands + rose[1] + rose[2] + (commands - 1);
    assert_eq!(
        (SPANS_MOST as u64 - 1) + dropped,
        opened,
        "kept spans under the root and dropped_spans are every command, store sample and \
         delivery of the request: {rose:?}"
    );
}

/// D5 A: "every request the ring records, a console and an unrouted one as their ingress span
/// alone". A dead letter replayed through `POST /api/dead-letters/replay` runs its command on the
/// host's thread while the console request is armed, so its trace holds a command span, its
/// external span and its store spans under a `console` root.
#[test]
fn a_replayed_dead_letter_is_a_console_trace_of_its_ingress_span_alone() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let decisions = directory.path().join("decisions.toml");
    std::fs::write(&decisions, "[\"relay.audit.Audit\"]\nrejected = true\n")
        .expect("the decisions file is written");
    let served = traced(
        RETRY,
        &["--decisions", decisions.to_str().expect("a UTF-8 path")],
    );
    let address = served.address;
    let (status, answer) = call(
        address,
        RETRY,
        "desk",
        "relay.desk.Take",
        &json!({"request_id": "r1"}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    let (status, letters) = exchange(address, "GET", "/api/dead-letters", None);
    assert_eq!(status, 200, "{letters}");
    let letter = letters["dead_letters"]
        .as_array()
        .and_then(|letters| letters.first())
        .unwrap_or_else(|| panic!("the rejected audit is kept as a dead letter: {letters}"))
        .clone();
    let (status, replayed) = exchange(
        address,
        "POST",
        "/api/dead-letters/replay",
        Some(&json!({"component": letter["component"], "id": letter["id"]})),
    );
    assert_eq!(status, 200, "{replayed}");
    let record = newest(address);
    assert_eq!(record["kind"], "console", "{record}");
    let trace = trace_of(address, &record, &ir(RETRY));
    let levels: Vec<Option<&str>> = spans(&trace)
        .iter()
        .map(|span| word(span, "level"))
        .collect();
    assert_eq!(
        levels,
        [Some("ingress")],
        "a console request's trace is its ingress span alone (D5 A): {trace:#}"
    );
}

/// Requests answered at once, commands on the host's thread and view reads beside it, each keep
/// their own spans: every trace passes the rules, a view request's spans are its root and one
/// view span, and a command request's hold no view span and one `OpenMatch` command span of its
/// own under the root.
#[test]
fn concurrent_requests_keep_their_own_spans() {
    let served = traced(RALLY, &[]);
    let address = served.address;
    let model = ir(RALLY);
    let (status, answer) = call(
        address,
        RALLY,
        TABLE,
        OPEN,
        &json!({"match_id": "m0", "target_score": 2}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    let threads: Vec<_> = (0..8)
        .map(|thread| {
            std::thread::spawn(move || {
                for round in 0..4 {
                    if thread % 2 == 0 {
                        let (status, answer) =
                            call(address, RALLY, TABLE, STATE, &json!({"match_id": "m0"}));
                        assert_eq!(status, 200, "{answer}");
                    } else {
                        let id = format!("m{thread}-{round}");
                        let (status, answer) = call(
                            address,
                            RALLY,
                            TABLE,
                            OPEN,
                            &json!({"match_id": id, "target_score": 2}),
                        );
                        assert!((200..300).contains(&status), "{status} {answer}");
                    }
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("each caller ends");
    }
    let records = records(address);
    assert_eq!(records.len(), 33, "every request is recorded");
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for record in &records {
        let trace = trace_of(address, record, &model);
        let kind = record["kind"].as_str().unwrap_or_default().to_owned();
        *kinds.entry(kind.clone()).or_default() += 1;
        let root = &spans(&trace)[0];
        let under: Vec<Option<&str>> = children(&trace, root)
            .into_iter()
            .map(|span| word(span, "level"))
            .collect();
        if kind == "view" {
            assert_eq!(under, [Some("view")], "{trace:#}");
            assert_eq!(spans(&trace).len(), 2, "{trace:#}");
            let _ = named(&trace, "view", STATE);
        } else {
            assert_eq!(under, [Some("command")], "{trace:#}");
            assert!(
                spans(&trace).iter().all(|span| !at(span, "view")),
                "{trace:#}"
            );
            let _ = named(&trace, "command", OPEN);
        }
    }
    assert_eq!(
        kinds,
        BTreeMap::from([("command".to_owned(), 17), ("view".to_owned(), 16)])
    );
}

/// A binding whose refused command escalates: the escalation's delivery is a binding span under
/// the refused attempt's command span, holding the command it invoked, and the trace passes the
/// rules.
#[test]
fn an_escalated_delivery_sits_under_the_refused_command() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let decisions = directory.path().join("decisions.toml");
    std::fs::write(&decisions, "[\"relay.audit.Audit\"]\nrejected = true\n")
        .expect("the decisions file is written");
    let served = traced(
        ESCALATE,
        &["--decisions", decisions.to_str().expect("a UTF-8 path")],
    );
    let address = served.address;
    let (status, answer) = call(
        address,
        ESCALATE,
        "desk",
        "relay.desk.Take",
        &json!({"request_id": "r1"}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    let trace = trace_of(address, &newest(address), &ir(ESCALATE));
    let audit = named(&trace, "command", "relay.audit.Audit");
    assert_eq!(word(audit, "result"), Some("refused"), "{trace:#}");
    let escalated = named(&trace, "binding", "note-escalated");
    assert_eq!(
        word(escalated, "parent_span_id"),
        word(audit, "span_id"),
        "{trace:#}"
    );
    let invoked: Vec<Option<&str>> = children(&trace, escalated)
        .into_iter()
        .filter(|span| at(span, "command"))
        .map(|span| word(span, "name"))
        .collect();
    assert_eq!(invoked, [Some("relay.desk.Note")], "{trace:#}");
}

/// "Every trace a run writes passes `problems`" (Outcome). ESS accepts a command that emits an
/// event another domain declares; its append lands a sample on the store of the component that
/// ran the command, labelled with the event's own domain (`catalogue.rs`, `Key::Stored` of each
/// emitted event), and the trace writes that span with the running component, which does not own
/// the event's domain: R21.
#[test]
fn a_command_emitting_another_domains_event_writes_a_trace_that_passes_the_rules() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let decisions = directory.path().join("decisions.toml");
    std::fs::write(&decisions, "[\"relay.audit.Audit\"]\nrejected = false\n")
        .expect("the decisions file is written");
    let served = traced(
        CROSS_EMIT,
        &["--decisions", decisions.to_str().expect("a UTF-8 path")],
    );
    let address = served.address;
    let (status, answer) = call(
        address,
        CROSS_EMIT,
        "desk",
        "relay.desk.Take",
        &json!({"request_id": "r1"}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    let record = newest(address);
    let _ = trace_of(address, &record, &ir(CROSS_EMIT));
}

/// D4 A: `--observe-traces` is refused, exit 2 before anything listens, beside `--stdin`,
/// `--front` and `--scenario`, as it is beside `--component`.
#[test]
fn observe_traces_is_refused_with_stdin_front_and_scenario() {
    for arguments in [
        &["--stdin", "--observe", "--observe-traces"][..],
        &["--front", "--observe-traces"][..],
        &["--scenario", "absent.yaml", "--observe-traces"][..],
    ] {
        let (code, stdout, stderr) = refused(RALLY, arguments);
        assert_eq!(code, Some(2), "{arguments:?}: {stdout}{stderr}");
        assert!(!stdout.contains("listening"), "{arguments:?}: {stdout}");
        assert!(
            stderr.contains("--observe-traces"),
            "{arguments:?}: {stderr}"
        );
    }
}

/// The trace route answers `GET` alone: `HEAD` of a known trace `405` with `Allow: GET`; a known
/// id in capitals, with a trailing slash or a segment after it, and the route with no id `404`.
#[test]
fn the_trace_route_answers_a_known_id_exactly() {
    let served = traced(RALLY, &[]);
    let address = served.address;
    let (status, answer) = call(
        address,
        RALLY,
        TABLE,
        OPEN,
        &json!({"match_id": "m1", "target_score": 2}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    let id = newest(address)["trace_id"]
        .as_str()
        .expect("a trace id")
        .to_owned();
    let (status, headers) = headers(address, "HEAD", &format!("/__spindle/traces/{id}"));
    assert_eq!(status, 405);
    assert!(
        headers.contains(&("allow".to_owned(), "GET".to_owned())),
        "{headers:?}"
    );
    for path in [
        format!("/__spindle/traces/{}", id.to_uppercase()),
        format!("/__spindle/traces/{id}/"),
        format!("/__spindle/traces/{id}/spans"),
        "/__spindle/traces".to_owned(),
        "/__spindle/traces/".to_owned(),
    ] {
        let (status, body) = exchange(address, "GET", &path, None);
        assert_eq!(status, 404, "{path}: {body}");
    }
    let (status, body) = exchange(address, "GET", &format!("/__spindle/traces/{id}"), None);
    assert_eq!(status, 200, "{body}");
}
