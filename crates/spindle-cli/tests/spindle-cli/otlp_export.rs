//! A served `run --observe --observe-traces` on an environment whose `[observe] otlp_traces`
//! names an `[http.<name>]` call exports each trace it records there as OTLP/HTTP with JSON
//! (`story:otlp-trace-export`), from a thread of its own that never holds a request, and counts
//! what it sent, what failed and what it dropped in `spindle_trace_exports_total`.
//!
//! Each case starts one `b10x-spindle run` of `examples/rally` on loopback, with the helpers of
//! the observe cases, and a receiver of its own on `127.0.0.1:0` standing in for a collector: it
//! records each request's line, headers and JSON body, and answers the status it holds at the
//! time, or, when told, reads the request and never answers. A case ends by dropping its run,
//! which kills the child. Every span a receiver got is checked against this file's own statement
//! of the mapping (D3), never the product's: the span `GET /__spindle/traces/{traceId}` answers
//! with the same id.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::observe::{exchange, root, route, samples, text};

const RALLY: &str = "examples/rally/ess";
const SYSTEM: &str = "rally";
const TABLE: &str = "rally-table";
const OPEN: &str = "rally.table.OpenMatch";
const STATE: &str = "rally.table.MatchState";
const FAMILY: &str = "spindle_trace_exports_total";

/// The one deadline of a case: start, requests and every wait of it end within it, well inside
/// the runner's 60 s kill.
const CASE: Duration = Duration::from_secs(30);
/// How long one read of the receiver may wait for a request's bytes.
const READ: Duration = Duration::from_secs(10);
/// How often a wait looks again.
const POLL: Duration = Duration::from_millis(20);

/// One request the receiver read: its request line, its headers (names in lower case), its body,
/// and the status it answered, `None` where it never answered.
#[derive(Debug, Clone)]
struct Received {
    line: String,
    headers: Vec<(String, String)>,
    body: Value,
    status: Option<u16>,
}

impl Received {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }
}

/// A collector stand-in on 127.0.0.1, its port bound and held for as long as it lives.
struct Receiver {
    address: SocketAddr,
    status: Arc<AtomicU16>,
    silent: Arc<AtomicBool>,
    received: Arc<Mutex<Vec<Received>>>,
}

impl Receiver {
    /// A receiver answering `status`, or never answering where `silent`.
    fn start(status: u16, silent: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the receiver binds");
        let address = listener.local_addr().expect("the receiver has an address");
        let answering = Arc::new(AtomicU16::new(status));
        let silent = Arc::new(AtomicBool::new(silent));
        let received = Arc::new(Mutex::new(Vec::new()));
        let held: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
        let (recorded, status, quiet) = (
            Arc::clone(&received),
            Arc::clone(&answering),
            Arc::clone(&silent),
        );
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let (recorded, status, quiet, held) = (
                    Arc::clone(&recorded),
                    Arc::clone(&status),
                    Arc::clone(&quiet),
                    Arc::clone(&held),
                );
                std::thread::spawn(move || answer(stream, &recorded, &status, &quiet, &held));
            }
        });
        Self {
            address,
            status: answering,
            silent,
            received,
        }
    }

    fn url(&self) -> String {
        format!("http://{}/v1/traces", self.address)
    }

    fn answer_with(&self, status: u16) {
        self.silent.store(false, Ordering::SeqCst);
        self.status.store(status, Ordering::SeqCst);
    }

    fn received(&self) -> Vec<Received> {
        self.received.lock().expect("the receiver's record").clone()
    }
}

/// Reads one request from `stream`, records it, and answers the status `status` holds, or holds
/// the connection open without a word where `silent` holds.
fn answer(
    stream: TcpStream,
    recorded: &Mutex<Vec<Received>>,
    status: &AtomicU16,
    silent: &AtomicBool,
    held: &Mutex<Vec<TcpStream>>,
) {
    let _ = stream.set_read_timeout(Some(READ));
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
    let mut headers = Vec::new();
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() {
            return;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim().to_owned());
            if name == "content-length" {
                length = value.parse().unwrap_or(0);
            }
            headers.push((name, value));
        }
    }
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let quiet = silent.load(Ordering::SeqCst);
    let status = status.load(Ordering::SeqCst);
    recorded
        .lock()
        .expect("the receiver's record")
        .push(Received {
            line: line.trim_end().to_owned(),
            headers,
            body: serde_json::from_slice(&body).unwrap_or(Value::Null),
            status: (!quiet).then_some(status),
        });
    let mut stream = reader.into_inner();
    if quiet {
        held.lock().expect("the held connections").push(stream);
        return;
    }
    let _ = write!(
        stream,
        "HTTP/1.1 {status} Answer\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
}

/// The environment of a case: laptop's `[provides]`, `[observe] otlp_traces = "otlp"` and
/// `[http.otlp]` posting to `url` within `timeout_ms`, its secret in `secret_env` where given.
fn environment(directory: &Path, url: &str, timeout_ms: u64, secret_env: Option<&str>) -> PathBuf {
    let secret = secret_env
        .map(|variable| format!("secret_env = \"{variable}\"\n"))
        .unwrap_or_default();
    let text = format!(
        "format = \"spindle-environment/1\"\nname = \"otlp\"\nos = \"linux\"\narch = \"x86_64\"\n\n\
         [provides]\n\"store.durable\" = [\"sqlite\", \"memory\"]\n\"store.ephemeral\" = [\"memory\"]\n\
         \"identity.mint\" = [\"uuid-v4\"]\nclock = [\"system\"]\ntimer = [\"tokio\"]\n\
         channel = [\"in-process\"]\nprojection = [\"in-process\"]\n\
         \"ingress.network\" = [\"http-loopback\"]\n\"ingress.command_line\" = [\"terminal\"]\n\
         \"external.*\" = [\"operator-prompt\"]\n\n\
         [observe]\notlp_traces = \"otlp\"\n\n\
         [http.otlp]\nmethod = \"POST\"\nurl = \"{url}\"\ntimeout_ms = {timeout_ms}\n{secret}"
    );
    let path = directory.join("otlp.toml");
    std::fs::write(&path, text).expect("the environment is written");
    path
}

/// A running `b10x-spindle run` with its stderr read line by line; killed when dropped.
struct Run {
    child: Child,
    address: SocketAddr,
    stderr: Arc<Mutex<Vec<String>>>,
    _directory: tempfile::TempDir,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Run {
    /// `run` of rally on the environment `url`, `timeout_ms` and `secret` make, with `--observe`,
    /// `arguments` and the variables `variables` set; listening before `deadline`.
    fn start(
        deadline: Instant,
        url: &str,
        timeout_ms: u64,
        secret: Option<(&str, &str)>,
        arguments: &[&str],
    ) -> Self {
        let directory =
            tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a temporary directory");
        let environment = environment(
            directory.path(),
            url,
            timeout_ms,
            secret.map(|(variable, _)| variable),
        );
        let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
        command
            .current_dir(root())
            .args(["run", RALLY, "--environment"])
            .arg(&environment)
            .arg("--state")
            .arg(directory.path().join("state"))
            .arg("--observe")
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some((variable, value)) = secret {
            command.env(variable, value);
        }
        let mut child = command.spawn().expect("b10x-spindle starts");
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let lines = child.stderr.take().expect("stderr is piped");
        let written = Arc::clone(&stderr);
        std::thread::spawn(move || {
            for line in BufReader::new(lines).lines() {
                let Ok(line) = line else { return };
                written.lock().expect("the stderr lines").push(line);
            }
        });
        let stdout = child.stdout.take().expect("stdout is piped");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(stdout).read_line(&mut line);
            let _ = sender.send(line);
        });
        let line = receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_default();
        let ready: Option<Value> = serde_json::from_str(&line).ok();
        let address = ready
            .as_ref()
            .and_then(|ready| ready["listening"].as_str())
            .and_then(|address| address.parse().ok());
        let Some(address) = address else {
            let _ = child.kill();
            let _ = child.wait();
            std::thread::sleep(Duration::from_millis(100));
            let said = stderr.lock().expect("the stderr lines").join("\n");
            panic!("run did not listen: its first line {line:?}, its stderr:\n{said}");
        };
        Self {
            child,
            address,
            stderr,
            _directory: directory,
        }
    }

    fn stderr(&self) -> Vec<String> {
        self.stderr.lock().expect("the stderr lines").clone()
    }

    /// Calls `operation` of rally's table at its route, each path variable taken from `body`.
    fn call(&self, operation: &str, body: &Value) -> (u16, Value) {
        let (method, template) = route(RALLY, TABLE, operation);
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
        exchange(self.address, &method, &path, body.as_ref())
    }

    /// Opens rally's match `match_id`: the status it answered.
    fn open_match(&self, match_id: &str) -> u16 {
        let (status, answer) = self.call(OPEN, &json!({"match_id": match_id, "target_score": 2}));
        assert!((200..300).contains(&status), "{status} {answer}");
        status
    }

    /// The records of the request log, newest first.
    fn records(&self) -> Vec<Value> {
        let (status, log) = exchange(self.address, "GET", "/__spindle/requests", None);
        assert_eq!(status, 200, "{log}");
        log["requests"].as_array().expect("requests").clone()
    }

    /// The trace id the newest record names.
    fn newest_trace(&self) -> String {
        let records = self.records();
        let newest = records.first().expect("a record");
        newest["trace_id"]
            .as_str()
            .unwrap_or_else(|| panic!("the record names its trace: {newest}"))
            .to_owned()
    }

    /// The trace the route answers for `trace_id`, answered `200`.
    fn trace(&self, trace_id: &str) -> Value {
        let (status, trace) = exchange(
            self.address,
            "GET",
            &format!("/__spindle/traces/{trace_id}"),
            None,
        );
        assert_eq!(status, 200, "{trace_id}: {trace}");
        trace
    }

    /// Every series of `spindle_trace_exports_total` a scrape holds now, by its `exported`.
    fn exports(&self) -> BTreeMap<String, f64> {
        let (status, _, body) = text(self.address, "GET", "/__spindle/metrics");
        assert_eq!(status, 200, "{body}");
        samples(&body)
            .into_iter()
            .filter_map(|(series, value)| {
                let exported = series
                    .strip_prefix(&format!("{FAMILY}{{exported=\""))?
                    .strip_suffix("\"}")?
                    .to_owned();
                Some((exported, value))
            })
            .collect()
    }
}

/// Waits until `probe` answers, at most `within` and never past `deadline`.
fn until<T>(
    deadline: Instant,
    within: Duration,
    what: &str,
    mut probe: impl FnMut() -> Option<T>,
) -> T {
    let ends = deadline.min(Instant::now() + within);
    loop {
        if let Some(found) = probe() {
            return found;
        }
        assert!(Instant::now() < ends, "{what} within {within:?}");
        std::thread::sleep(POLL);
    }
}

/// `exported` among `exports` equals `count`.
fn holds(exports: &BTreeMap<String, f64>, exported: &str, count: f64) -> bool {
    exports
        .get(exported)
        .is_some_and(|value| (*value - count).abs() < f64::EPSILON)
}

/// The lines of `stderr` saying the export to `otlp` fails.
fn failing(stderr: &[String]) -> Vec<String> {
    stderr
        .iter()
        .filter(|line| line.contains("`otlp`") && line.contains("trace export failing"))
        .cloned()
        .collect()
}

/// The lines of `stderr` saying the export to `otlp` succeeds again.
fn recovering(stderr: &[String]) -> Vec<String> {
    stderr
        .iter()
        .filter(|line| line.contains("`otlp`") && line.contains("succeeds again"))
        .cloned()
        .collect()
}

/// The value of an OTLP attribute list's `key`.
fn attribute<'a>(attributes: &'a Value, key: &str) -> Option<&'a Value> {
    attributes
        .as_array()?
        .iter()
        .find(|attribute| attribute["key"] == key)
        .map(|attribute| &attribute["value"])
}

/// The `service.name` of a resource.
fn service(resource: &Value) -> String {
    attribute(&resource["resource"]["attributes"], "service.name")
        .and_then(|value| value["stringValue"].as_str())
        .unwrap_or_else(|| panic!("a resource names its service: {resource}"))
        .to_owned()
}

/// Every span of an `ExportTraceServiceRequest`, with the service of its resource.
fn received_spans(body: &Value) -> Vec<(String, Value)> {
    let mut spans = Vec::new();
    for resource in body["resourceSpans"].as_array().expect("resourceSpans") {
        let named = service(resource);
        for scope in resource["scopeSpans"].as_array().expect("scopeSpans") {
            for span in scope["spans"].as_array().expect("spans") {
                spans.push((named.clone(), span.clone()));
            }
        }
    }
    spans
}

/// Every trace id of a body.
fn trace_ids(body: &Value) -> BTreeSet<String> {
    received_spans(body)
        .iter()
        .map(|(_, span)| span["traceId"].as_str().expect("a traceId").to_owned())
        .collect()
}

/// This file's statement of D3: the name, kind, status and attributes of the span of a trace.
fn expected(span: &Value, first: bool, dropped: Option<u64>) -> (String, i64, i64, Value) {
    let word = |field: &str| span[field].as_str();
    let level = word("level").expect("a level");
    let mut name = vec![level];
    if level == "store" {
        name.extend(word("access"));
    }
    name.extend(word("name").or_else(|| word("kind")));
    let kind = match level {
        "ingress" => 2,
        "binding" => 5,
        "external" if word("source") == Some("call") => 3,
        _ => 1,
    };
    let code = if word("result") == Some("failed") {
        2
    } else {
        0
    };
    let mut attributes: Vec<Value> = [
        "level",
        "kind",
        "name",
        "domain",
        "component",
        "access",
        "source",
        "result",
    ]
    .iter()
    .filter_map(|field| {
        word(field).map(
            |value| json!({"key": format!("spindle.{field}"), "value": {"stringValue": value}}),
        )
    })
    .collect();
    if let Some(dropped) = dropped.filter(|_| first) {
        attributes.push(json!({
            "key": "spindle.dropped_spans",
            "value": {"intValue": dropped.to_string()},
        }));
    }
    (name.join(" "), kind, code, Value::Array(attributes))
}

/// An attribute list, sorted by key, to compare as a set.
fn sorted(attributes: &Value) -> Vec<Value> {
    let mut list = attributes.as_array().cloned().unwrap_or_default();
    list.sort_by(|a, b| a["key"].as_str().cmp(&b["key"].as_str()));
    list
}

/// Every span of `body` is the span the route answers for its trace, mapped as D3 states, in the
/// resource of its component; and each trace id's spans are as many as the route's.
fn check(run: &Run, body: &Value) {
    let spans = received_spans(body);
    let traces: BTreeMap<String, Value> = trace_ids(body)
        .into_iter()
        .map(|trace_id| {
            let trace = run.trace(&trace_id);
            (trace_id, trace)
        })
        .collect();
    let mut per_trace: BTreeMap<String, usize> = BTreeMap::new();
    for (named, span) in &spans {
        let trace_id = span["traceId"].as_str().expect("a traceId");
        *per_trace.entry(trace_id.to_owned()).or_default() += 1;
        let trace = &traces[trace_id];
        let listed = trace["spans"].as_array().expect("the route's spans");
        let ids: BTreeSet<&str> = listed
            .iter()
            .filter_map(|listed| listed["span_id"].as_str())
            .collect();
        let first = listed
            .iter()
            .find(|listed| {
                listed["parent_span_id"]
                    .as_str()
                    .is_none_or(|parent| !ids.contains(parent))
            })
            .and_then(|listed| listed["span_id"].as_str());
        let span_id = span["spanId"].as_str().expect("a spanId");
        let routed = listed
            .iter()
            .find(|listed| listed["span_id"] == span_id)
            .unwrap_or_else(|| panic!("{span_id} is a span of {trace:#}"));
        assert_eq!(
            span.get("parentSpanId").and_then(Value::as_str),
            routed["parent_span_id"].as_str(),
            "{span} {routed}"
        );
        let start = routed["start_us"].as_u64().expect("start_us");
        let duration = routed["duration_us"].as_u64().expect("duration_us");
        assert_eq!(
            (&span["startTimeUnixNano"], &span["endTimeUnixNano"]),
            (
                &json!((start * 1000).to_string()),
                &json!(((start + duration) * 1000).to_string())
            ),
            "{span} {routed}"
        );
        let (name, kind, code, attributes) = expected(
            routed,
            first == Some(span_id),
            trace["dropped_spans"].as_u64(),
        );
        assert_eq!(
            (&span["name"], &span["kind"], &span["status"]),
            (&json!(name), &json!(kind), &json!({"code": code})),
            "{span} {routed}"
        );
        assert_eq!(
            sorted(&span["attributes"]),
            sorted(&attributes),
            "{span} {routed}"
        );
        let component = routed["component"].as_str().unwrap_or(SYSTEM);
        assert_eq!(named, component, "{span} {routed}");
    }
    for (trace_id, count) in per_trace {
        let trace = &traces[&trace_id];
        assert_eq!(
            Some(count),
            trace["spans"].as_array().map(Vec::len),
            "{trace_id}: {body:#} {trace:#}"
        );
    }
}

#[test]
fn an_open_match_reaches_the_receiver() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200, false);
    let run = Run::start(deadline, &receiver.url(), 2000, None, &["--observe-traces"]);
    run.open_match("m1");
    until(deadline, Duration::from_secs(5), "a body", || {
        (!receiver.received().is_empty()).then_some(())
    });
    let trace_id = run.newest_trace();
    let exports = until(deadline, Duration::from_secs(5), "sent 1", || {
        Some(run.exports()).filter(|exports| holds(exports, "sent", 1.0))
    });
    assert_eq!(exports.len(), 1, "no failed or dropped series: {exports:?}");
    let got = receiver.received();
    let [one] = got.as_slice() else {
        panic!("exactly one request: {got:#?}");
    };
    assert_eq!(one.line, "POST /v1/traces HTTP/1.1", "{one:?}");
    assert_eq!(one.header("content-type"), Some("application/json"));
    assert_eq!(
        trace_ids(&one.body),
        BTreeSet::from([trace_id]),
        "{:#}",
        one.body
    );
    check(&run, &one.body);
    let resources = one.body["resourceSpans"].as_array().expect("resourceSpans");
    let services: BTreeSet<String> = resources.iter().map(service).collect();
    assert_eq!(
        services,
        BTreeSet::from(
            ["rally-table", "rally-player-west", "rally-player-east"].map(str::to_owned)
        )
    );
    for resource in resources {
        assert_eq!(
            attribute(&resource["resource"]["attributes"], "service.namespace"),
            Some(&json!({"stringValue": SYSTEM})),
            "{resource}"
        );
        for scope in resource["scopeSpans"].as_array().expect("scopeSpans") {
            assert_eq!(
                scope["scope"],
                json!({"name": "b10x-spindle", "version": env!("CARGO_PKG_VERSION")})
            );
        }
    }
}

#[test]
fn every_exported_trace_is_the_one_the_route_answers() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200, false);
    let run = Run::start(deadline, &receiver.url(), 2000, None, &["--observe-traces"]);
    run.open_match("m1");
    let (status, answer) = run.call(STATE, &json!({"match_id": "m1"}));
    assert_eq!(status, 200, "{answer}");
    let (status, model) = exchange(run.address, "GET", "/api/model", None);
    assert_eq!(status, 200, "{model}");
    let records = run.records();
    let named: BTreeSet<String> = records
        .iter()
        .map(|record| record["trace_id"].as_str().expect("a trace id").to_owned())
        .collect();
    assert_eq!(named.len(), 3, "{records:#?}");
    let got = until(deadline, Duration::from_secs(5), "three traces", || {
        let got = receiver.received();
        let ids: BTreeSet<String> = got.iter().flat_map(|got| trace_ids(&got.body)).collect();
        (ids.len() >= 3).then_some(got)
    });
    let mut view = false;
    let mut console = false;
    for one in &got {
        assert!(
            trace_ids(&one.body).is_subset(&named),
            "every trace id is one a record names: {:#}",
            one.body
        );
        check(&run, &one.body);
        for (named, span) in received_spans(&one.body) {
            let level = attribute(&span["attributes"], "spindle.level");
            if level == Some(&json!({"stringValue": "view"})) {
                assert_eq!(span["kind"], 1, "{span}");
                view = true;
            }
            if span["name"] == "ingress console" {
                assert_eq!(named, SYSTEM, "{span}");
                console = true;
            }
        }
    }
    assert!(view, "the view's trace holds a view span: {got:#?}");
    assert!(console, "the console's root is exported: {got:#?}");
}

#[test]
fn an_unreachable_receiver_drops_and_counts() {
    let deadline = Instant::now() + CASE;
    // The port is held for the whole case by a socket bound to it that never listens, so no
    // other process takes it and a connection to it is refused.
    let held = rustix::net::socket(
        rustix::net::AddressFamily::INET,
        rustix::net::SocketType::STREAM,
        None,
    )
    .expect("a socket");
    rustix::net::bind(
        &held,
        &std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 0),
    )
    .expect("a port binds");
    let port =
        std::net::SocketAddrV4::try_from(rustix::net::getsockname(&held).expect("an address"))
            .expect("an IPv4 address")
            .port();
    let url = format!("http://127.0.0.1:{port}/v1/traces");
    let run = Run::start(deadline, &url, 2000, None, &["--observe-traces"]);
    assert_eq!(run.open_match("m1"), 202);
    let trace = run.trace(&run.newest_trace());
    let root = &trace["spans"][0];
    assert_eq!(
        (&root["level"], &root["name"], &root["component"]),
        (&json!("ingress"), &json!(OPEN), &json!(TABLE)),
        "{trace:#}"
    );
    let exports = until(deadline, Duration::from_secs(5), "failed 1", || {
        Some(run.exports()).filter(|exports| holds(exports, "failed", 1.0))
    });
    assert!(!exports.contains_key("sent"), "{exports:?}");
    let lines = until(deadline, Duration::from_secs(5), "a failing line", || {
        Some(failing(&run.stderr())).filter(|lines| !lines.is_empty())
    });
    let [line] = lines.as_slice() else {
        panic!("one line: {lines:?}");
    };
    assert!(!line.contains(&port.to_string()), "{line}");
    assert!(
        !run.stderr()
            .iter()
            .any(|line| line.contains(&format!("127.0.0.1:{port}"))),
        "{:?}",
        run.stderr()
    );
}

#[test]
fn a_failing_receiver_counts_and_recovers() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(503, false);
    let run = Run::start(deadline, &receiver.url(), 2000, None, &["--observe-traces"]);
    run.open_match("m1");
    until(deadline, Duration::from_secs(2), "failed 1", || {
        Some(run.exports()).filter(|exports| holds(exports, "failed", 1.0))
    });
    let lines = until(deadline, Duration::from_secs(2), "a failing line", || {
        Some(failing(&run.stderr())).filter(|lines| !lines.is_empty())
    });
    let [line] = lines.as_slice() else {
        panic!("one line: {lines:?}");
    };
    assert!(line.contains("503"), "{line}");
    receiver.answer_with(200);
    std::thread::sleep(Duration::from_millis(300));
    run.open_match("m2");
    let second = run.newest_trace();
    until(deadline, Duration::from_secs(2), "the second trace", || {
        receiver
            .received()
            .iter()
            .any(|got| got.status == Some(200) && trace_ids(&got.body).contains(&second))
            .then_some(())
    });
    let exports = until(deadline, Duration::from_secs(2), "sent 1", || {
        Some(run.exports()).filter(|exports| holds(exports, "sent", 1.0))
    });
    assert!(holds(&exports, "failed", 1.0), "{exports:?}");
    let recovered = until(deadline, Duration::from_secs(2), "a recovery line", || {
        Some(recovering(&run.stderr())).filter(|lines| !lines.is_empty())
    });
    assert_eq!(recovered.len(), 1, "{recovered:?}");
    assert_eq!(failing(&run.stderr()).len(), 1, "{:?}", run.stderr());
}

#[test]
fn a_receiver_past_its_timeout_counts_failed() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200, true);
    let run = Run::start(deadline, &receiver.url(), 500, None, &["--observe-traces"]);
    let asked = Instant::now();
    run.open_match("m1");
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "answered in {:?}",
        asked.elapsed()
    );
    let early = run.exports();
    if asked.elapsed() < Duration::from_millis(400) {
        assert!(!early.contains_key("failed"), "{early:?}");
    } else {
        eprintln!(
            "the scrape returned {:?} after the request, past 400 ms: its absence of a failed \
             series is not asserted",
            asked.elapsed()
        );
    }
    let exports = until(deadline, Duration::from_secs(2), "failed 1", || {
        Some(run.exports()).filter(|exports| holds(exports, "failed", 1.0))
    });
    assert!(!exports.contains_key("sent"), "{exports:?}");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(receiver.received().len(), 1, "{:?}", receiver.received());
}

#[test]
fn a_stalled_receiver_holds_no_request() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200, true);
    let run = Run::start(
        deadline,
        &receiver.url(),
        2000,
        None,
        &["--observe-traces", "--observe-requests", "2"],
    );
    let asked = Instant::now();
    for index in 1..=6 {
        run.open_match(&format!("m{index}"));
    }
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "six requests answered in {:?}",
        asked.elapsed()
    );
    let exports = run.exports();
    assert!(
        exports
            .get("dropped")
            .is_some_and(|dropped| *dropped >= 1.0),
        "{exports:?}"
    );
    assert!(!exports.contains_key("failed"), "{exports:?}");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "the scrape ran inside the first post's hold: {:?}",
        asked.elapsed()
    );
    drop(run);
    drop(receiver);
}

#[test]
fn the_call_carries_its_secret() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200, false);
    let run = Run::start(
        deadline,
        &receiver.url(),
        2000,
        Some(("SPINDLE_TEST_OTLP_TOKEN", "otlp-test-secret")),
        &["--observe-traces"],
    );
    run.open_match("m1");
    let got = until(deadline, Duration::from_secs(5), "a body", || {
        Some(receiver.received()).filter(|got| !got.is_empty())
    });
    assert_eq!(
        got[0].header("authorization"),
        Some("Bearer otlp-test-secret"),
        "{got:?}"
    );
}

#[test]
fn without_observe_traces_nothing_is_exported() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200, false);
    let run = Run::start(deadline, &receiver.url(), 2000, None, &[]);
    until(deadline, Duration::from_secs(5), "the line", || {
        run.stderr()
            .iter()
            .any(|line| {
                line.contains("[observe] otlp_traces is not exported: run --observe-traces")
            })
            .then_some(())
    });
    run.open_match("m1");
    std::thread::sleep(Duration::from_secs(1));
    assert!(receiver.received().is_empty(), "{:?}", receiver.received());
    assert_eq!(run.exports(), BTreeMap::new());
}
