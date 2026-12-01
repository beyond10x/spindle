//! The control process: what it serves, to whom, and what it keeps.
//!
//! Each case deploys the fixture system `tests/fixtures/notes` (two components, `pad` reached over
//! the network and `shelf` reached only by a binding) on the process target, every instance a
//! `spindle-control-fixture` process that runs its component on `spindle-host`, sends its
//! telemetry and, for `pad`, serves its ingress. Answers are validated against the JSON Schema
//! ESS generates for `spindle.observe` (`ess/generated/jsonschema`), read by ESS's own
//! `schema-contract`.
//!
//! Every wait reads the test's one deadline (`deadline.rs`), made at its start.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::Value;
use spindle_control::{Clock, Control, History, Options, PlacementDocument};
use spindle_target::Artifact;

use crate::deadline::{self, ANSWER, DIAGNOSIS, Deadline, Lines, STARTUP};

/// The telemetry period the fixture instances run with.
const PERIOD_MS: u64 = 200;
/// How many lines of an instance's console a failed wait names.
const CONSOLE_TAIL: usize = 20;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn spec() -> PathBuf {
    root().join("tests/fixtures/notes")
}

fn environment() -> PathBuf {
    root().join("tests/fixtures/loopback.toml")
}

/// A placement of one `pad` and one `shelf` instance on one process target; `pad` takes the
/// extra settings in `pad_settings`, `shelf` those in `shelf_settings`.
fn placement(pad_settings: &str, shelf_settings: &str) -> String {
    format!(
        r#"format = "spindle-placement/1"

[[targets]]
id = "host"
kind = "Process"
environment = "loopback"

[[instances]]
id = "pad-0"
component = "pad"
target = "host"
settings = {{ period_ms = "{PERIOD_MS}", seed_note = "n-1"{pad_settings} }}

[[instances]]
id = "shelf-0"
component = "shelf"
target = "host"
settings = {{ period_ms = "{PERIOD_MS}"{shelf_settings} }}
"#
    )
}

pub(crate) struct Deployed {
    pub(crate) control: Control,
    work: tempfile::TempDir,
}

pub(crate) fn deploy(placement: &str) -> Deployed {
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a work directory");
    let loaded = spindle_spec::load(&spec()).expect("the fixture compiles");
    let text = std::fs::read_to_string(environment()).expect("the environment is read");
    let environment_document =
        spindle_capability::Environment::parse(&text).expect("the environment parses");
    let placement = PlacementDocument::parse(placement).expect("the placement parses");
    let fixture = PathBuf::from(env!("CARGO_BIN_EXE_spindle-control-fixture"));
    let args = vec![
        spec().display().to_string(),
        environment().display().to_string(),
    ];
    let control = Control::start(
        loaded.ir,
        environment_document,
        placement,
        Box::new(move |_component: &str| Artifact::HostBinary {
            path: fixture.clone(),
            args: args.clone(),
        }),
        Options::new(work.path()),
    )
    .expect("the control process starts");
    Deployed { control, work }
}

/// One answered request: its status and body.
pub(crate) struct Answered {
    pub(crate) status: u16,
    pub(crate) body: String,
}

/// The status and body of the raw answer `raw`, a chunked body joined; `None` without a status
/// line.
fn answered(raw: &[u8]) -> Option<Answered> {
    let text = String::from_utf8_lossy(raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())?;
    let body = if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        unchunk(body)
    } else {
        body.to_owned()
    };
    Some(Answered { status, body })
}

/// `method path` with `host` as the `Host` header, `headers` and `body` beside it, answered
/// within `deadline`; a request that is not answered in time panics naming it.
pub(crate) fn request(
    address: SocketAddr,
    method: &str,
    path: &str,
    host: &str,
    headers: &[(&str, &str)],
    body: &str,
    deadline: &Deadline,
) -> Answered {
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    let raw = deadline::exchange(address, head.as_bytes(), deadline).unwrap_or_else(|error| {
        panic!(
            "{method} {path} at {address}: {error} after {:?}",
            deadline.elapsed()
        )
    });
    answered(&raw).unwrap_or_else(|| {
        panic!(
            "{method} {path} at {address}: no status line in {:?}",
            String::from_utf8_lossy(&raw)
        )
    })
}

fn unchunk(mut body: &str) -> String {
    let mut out = String::new();
    while let Some((size, rest)) = body.split_once("\r\n") {
        let Ok(size) = usize::from_str_radix(size.trim(), 16) else {
            break;
        };
        if size == 0 || rest.len() < size {
            break;
        }
        out.push_str(&rest[..size]);
        body = rest[size..].trim_start_matches("\r\n");
    }
    out
}

fn get(control: &Control, path: &str, deadline: &Deadline) -> Answered {
    let address = control.local_addr();
    request(
        address,
        "GET",
        path,
        &format!("127.0.0.1:{}", address.port()),
        &[],
        "",
        deadline,
    )
}

pub(crate) fn with_token(control: &Control, path: &str) -> String {
    let separator = if path.contains('?') { '&' } else { '?' };
    format!("{path}{separator}t={}", control.token())
}

/// The validator of `spindle.observe.<name>`, from the schema ESS generates.
fn validator(name: &str) -> schema_contract::bundle::RootValidator {
    let path = root().join(format!(
        "../../ess/generated/jsonschema/schema/types/spindle.observe.{name}.schema.json"
    ));
    let source = std::fs::read_to_string(&path).expect("the schema is read");
    let root = format!("spindle.observe.{name}.document");
    let bundle = schema_contract::bundle::import_document(
        &source,
        &root,
        &BTreeSet::new(),
        schema_contract::bundle::Dialect::Draft202012,
    )
    .expect("the schema imports");
    bundle.validator(&root).expect("the root compiles")
}

/// The state of each instance in `deployment`, by id; an answer without a list of instances fails.
fn states(deployment: &Value) -> Vec<(String, String)> {
    deployment["instances"]
        .as_array()
        .unwrap_or_else(|| panic!("the deployment answer lists no instances: {deployment}"))
        .iter()
        .map(|instance| {
            (
                instance["instance_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                instance["state"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// A deployment answer without its list of instances is no answer that every instance is in a
/// state: the wait fails on it rather than taking it as all of them.
#[test]
fn a_deployment_answer_without_instances_fails_the_wait() {
    for answer in [
        serde_json::json!({}),
        serde_json::json!({"instances": "pad-0"}),
    ] {
        let read = std::panic::catch_unwind(|| states(&answer));
        assert!(read.is_err(), "{answer} was read as the states {read:?}");
    }
}

/// What a wait that ran out of time names, `instance` first and then every other instance: its
/// state in `/api/deployment`, read within [`DIAGNOSIS`], and the end of its console.
fn diagnosis(deployed: &Deployed, instance: &str) -> String {
    let control = &deployed.control;
    let address = control.local_addr();
    let path = with_token(control, "/api/deployment");
    let raw = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        address.port()
    );
    let listed = deadline::exchange(address, raw.as_bytes(), &Deadline::after(DIAGNOSIS))
        .map_err(|error| error.to_string())
        .and_then(|raw| {
            answered(&raw)
                .and_then(|answered| serde_json::from_str::<Value>(&answered.body).ok())
                .and_then(|deployment| deployment["instances"].as_array().cloned())
                .ok_or_else(|| "no list of instances".to_owned())
        });
    let mut ids = vec![instance.to_owned()];
    if let Ok(listed) = &listed {
        ids.extend(
            listed
                .iter()
                .filter_map(|listed| listed["instance_id"].as_str())
                .filter(|id| *id != instance)
                .map(str::to_owned),
        );
    }
    ids.iter()
        .map(|id| {
            let state = match &listed {
                Ok(listed) => listed
                    .iter()
                    .find(|listed| listed["instance_id"] == id.as_str())
                    .and_then(|listed| listed["state"].as_str())
                    .unwrap_or("not listed")
                    .to_owned(),
                Err(error) => format!("unread ({error})"),
            };
            let console = deployed
                .work
                .path()
                .join("consoles")
                .join(format!("{id}.log"));
            let tail = match std::fs::read_to_string(&console) {
                Ok(text) => {
                    let lines = text.lines().collect::<Vec<_>>();
                    lines[lines.len().saturating_sub(CONSOLE_TAIL)..].join("\n")
                }
                Err(error) => format!("(unread: {error})"),
            };
            format!(
                "{id} is {state} in /api/deployment; the end of its console {}:\n{tail}",
                console.display()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Waits until every instance of the deployment answer is `state`, at most [`STARTUP`] and never
/// past `deadline`.
pub(crate) fn until_every_instance_is(
    control: &Control,
    state: &str,
    deadline: &Deadline,
) -> Value {
    let within = deadline.step(STARTUP);
    loop {
        let answered = get(control, &with_token(control, "/api/deployment"), &within);
        assert_eq!(answered.status, 200, "{}", answered.body);
        let deployment: Value = serde_json::from_str(&answered.body).expect("JSON");
        let seen = states(&deployment);
        if seen.iter().all(|(_, seen)| seen == state) {
            return deployment;
        }
        assert!(
            !within.passed(),
            "waiting for every instance to be {state}: the instances are {seen:?} after {:?}",
            deadline.elapsed()
        );
        within.pause();
    }
}

/// Waits until `instance`'s ingress answers its own view `/pad/views/AllNotes`, at most
/// [`STARTUP`] and never past `deadline`; its body. Out of time, it panics naming the step, the
/// instance's state and the end of its console.
pub(crate) fn until_ingress_answers(
    deployed: &Deployed,
    instance: &str,
    deadline: &Deadline,
) -> String {
    let control = &deployed.control;
    let ingress = control
        .ingress(instance)
        .unwrap_or_else(|| panic!("{instance} has no ingress"));
    let own_path = "/pad/views/AllNotes";
    let raw = format!(
        "GET {own_path} HTTP/1.1\r\nHost: {ingress}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n\r\n",
        control.ingress_token()
    );
    let within = deadline.step(STARTUP);
    loop {
        if let Some(answered) = deadline::exchange(ingress, raw.as_bytes(), &within)
            .ok()
            .and_then(|raw| answered(&raw))
            && answered.status == 200
        {
            return answered.body;
        }
        if within.passed() {
            panic!(
                "waiting for {instance}'s ingress at {ingress} to answer {own_path}: no answer \
                 after {:?}; {}",
                deadline.elapsed(),
                diagnosis(deployed, instance)
            );
        }
        within.pause();
    }
}

/// One message of `GET /api/stream`.
#[derive(Debug)]
struct Message {
    event: String,
    data: Value,
}

/// An open `GET /api/stream`.
struct Stream {
    lines: Lines,
}

impl Stream {
    /// Opens the stream and reads its status line, within [`ANSWER`] and `deadline`.
    fn open(control: &Control, deadline: &Deadline) -> Self {
        let address = control.local_addr();
        let path = with_token(control, "/api/stream");
        let raw = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            address.port()
        );
        let within = deadline.step(ANSWER);
        let mut lines = Lines::open(address, raw.as_bytes(), &within)
            .unwrap_or_else(|error| panic!("opening the stream: {error}"));
        let status = lines.next(&within).unwrap_or_else(|| {
            panic!(
                "opening the stream: no status line after {:?}",
                deadline.elapsed()
            )
        });
        assert!(status.contains(" 200 "), "the stream answers {status}");
        Self { lines }
    }

    /// The next message, waiting until `deadline`; `None` when none arrived by then. Chunk-size
    /// lines and blank lines between messages are skipped.
    fn next(&mut self, deadline: &Deadline) -> Option<Message> {
        let mut event = None;
        while let Some(line) = self.lines.next(deadline) {
            if let Some(name) = line.strip_prefix("event: ") {
                event = Some(name.to_owned());
            } else if let Some(data) = line.strip_prefix("data: ") {
                let data = serde_json::from_str(data).expect("a message's data is JSON");
                return Some(Message {
                    event: event.take().unwrap_or_else(|| "message".to_owned()),
                    data,
                });
            }
        }
        None
    }
}

#[test]
fn a_request_without_the_token_is_refused() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    let address = control.local_addr();
    let host = format!("127.0.0.1:{}", address.port());
    let token = control.token().to_owned();
    let wrong = format!("{token}x");
    let bearer = format!("Bearer {wrong}");
    for (path, headers) in [
        ("/api/deployment".to_owned(), vec![]),
        (format!("/api/deployment?t={wrong}"), vec![]),
        ("/api/deployment?t=".to_owned(), vec![]),
        (
            "/api/deployment".to_owned(),
            vec![("Authorization", bearer.as_str())],
        ),
    ] {
        let answered = request(address, "GET", &path, &host, &headers, "", &deadline);
        assert!(
            (400..500).contains(&answered.status),
            "{path} {headers:?} answered {}",
            answered.status
        );
        for carried in ["pad-0", "shelf-0", "instances", "notes"] {
            assert!(
                !answered.body.contains(carried),
                "{path} {headers:?} carries {carried}: {}",
                answered.body
            );
        }
    }
    let right = format!("Bearer {token}");
    assert_eq!(
        request(
            address,
            "GET",
            "/api/deployment",
            &host,
            &[("Authorization", &right)],
            "",
            &deadline
        )
        .status,
        200
    );
    assert_eq!(
        get(control, &with_token(control, "/api/deployment"), &deadline).status,
        200
    );
}

#[test]
fn a_request_with_a_foreign_host_header_is_refused() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    let address = control.local_addr();
    let port = address.port();
    let path = with_token(control, "/api/deployment");
    for foreign in [
        format!("example.test:{port}"),
        "127.0.0.1".to_owned(),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
        format!("localhost.example.test:{port}"),
    ] {
        let answered = request(address, "GET", &path, &foreign, &[], "", &deadline);
        assert!(
            (400..500).contains(&answered.status),
            "Host {foreign} answered {}",
            answered.status
        );
        assert!(!answered.body.contains("pad-0"), "{}", answered.body);
    }
    for own in [format!("127.0.0.1:{port}"), format!("localhost:{port}")] {
        let answered = request(address, "GET", &path, &own, &[], "", &deadline);
        assert_eq!(answered.status, 200, "Host {own}: {}", answered.body);
    }
}

#[test]
fn the_listener_binds_loopback_only() {
    let deployed = deploy(&placement("", ""));
    let address = deployed.control.local_addr();
    assert_eq!(address.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert_ne!(address.port(), 0);
    assert!(
        deployed
            .control
            .url()
            .starts_with(&format!("http://127.0.0.1:{}/?t=", address.port())),
        "{}",
        deployed.control.url()
    );
}

#[test]
fn the_deployment_answer_validates_against_its_schema() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    let deployment = until_every_instance_is(control, "Running", &deadline);
    let errors = validator("Deployment").validate(&deployment);
    assert!(errors.is_empty(), "{errors:?}\n{deployment:#}");

    let names = |key: &str, field: &str| -> Vec<String> {
        deployment[key]
            .as_array()
            .expect("a list")
            .iter()
            .map(|item| item[field].as_str().expect("a name").to_owned())
            .collect()
    };
    assert_eq!(deployment["system"], "notes");
    assert_eq!(names("components", "name"), ["pad", "shelf"]);
    assert_eq!(names("bindings", "name"), ["shelve-note"]);
    assert_eq!(names("instances", "instance_id"), ["pad-0", "shelf-0"]);
    let binding = &deployment["bindings"][0];
    assert_eq!(binding["kind"], "event");
    assert_eq!(binding["from"], "pad");
    assert_eq!(binding["to"], "shelf");
    assert_eq!(binding["event"], "notes.pad.NoteWritten");
    assert_eq!(binding["command"], "notes.shelf.ShelveNote");
    let pad = &deployment["components"][0];
    assert_eq!(pad["commands"], serde_json::json!(["notes.pad.WriteNote"]));
    assert_eq!(pad["views"], serde_json::json!(["notes.pad.AllNotes"]));
    for instance in deployment["instances"].as_array().expect("instances") {
        assert_eq!(instance["target"], "host");
        assert_eq!(instance["target_kind"], "Process");
        assert!(instance["started_at"].is_string(), "{instance}");
    }
}

#[test]
fn the_stream_carries_one_sample_per_instance_per_period() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    let mut stream = Stream::open(control, &deadline);
    let sample = validator("Sample");
    let mut seen: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let within = deadline.step(STARTUP);
    let mut samples = 0;
    while samples < 6 {
        let message = stream.next(&within).unwrap_or_else(|| {
            panic!(
                "waiting for six samples: seen {seen:?} after {:?}",
                deadline.elapsed()
            )
        });
        if message.event != "sample" {
            continue;
        }
        let errors = sample.validate(&message.data);
        assert!(errors.is_empty(), "{errors:?}\n{:#}", message.data);
        assert_eq!(message.data["period_ms"], PERIOD_MS);
        // story:deployed-queue-gauges D6: the stream leaves an instance's reading out.
        assert!(
            message.data.get("queues").is_none(),
            "a streamed sample carries queues: {:#}",
            message.data
        );
        let instance = message.data["instance_id"]
            .as_str()
            .expect("an id")
            .to_owned();
        let sequences = seen.entry(instance.clone()).or_default();
        if sequences.len() == 3 {
            continue;
        }
        sequences.push(message.data["sequence"].as_u64().expect("a sequence"));
        samples += 1;
    }
    assert_eq!(
        seen.keys().collect::<Vec<_>>(),
        ["pad-0", "shelf-0"],
        "{seen:?}"
    );
    for (instance, sequences) in &seen {
        assert_eq!(sequences.len(), 3, "{instance}: {sequences:?}");
        assert!(
            sequences.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "{instance} is not sampled once per period: {sequences:?}"
        );
    }
}

#[test]
fn a_state_change_is_streamed() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ", exit_after_ms = \"3000\""));
    let control = &deployed.control;
    let mut stream = Stream::open(control, &deadline);
    let changes = validator("StateChange");
    let within = deadline.step(STARTUP);
    let mut exited = Vec::new();
    while exited.is_empty() {
        let message = stream.next(&within).unwrap_or_else(|| {
            panic!(
                "waiting for shelf-0 to exit: no state change after {:?}",
                deadline.elapsed()
            )
        });
        if message.event == "state" && message.data["instance_id"] == "shelf-0" {
            exited.push(message.data);
        }
    }
    let settle = deadline.step(Duration::from_millis(PERIOD_MS * 5));
    while let Some(message) = stream.next(&settle) {
        if message.event == "state" && message.data["instance_id"] == "shelf-0" {
            exited.push(message.data);
        }
    }
    assert_eq!(exited.len(), 1, "{exited:#?}");
    let change = &exited[0];
    let errors = changes.validate(change);
    assert!(errors.is_empty(), "{errors:?}\n{change:#}");
    assert_eq!(change["from"], "Running");
    assert_eq!(change["to"], "Exited");
    let deployment: Value = serde_json::from_str(
        &get(control, &with_token(control, "/api/deployment"), &deadline).body,
    )
    .expect("JSON");
    let states = states(&deployment);
    assert_eq!(
        states,
        [
            ("pad-0".to_owned(), "Running".to_owned()),
            ("shelf-0".to_owned(), "Exited".to_owned())
        ]
    );
}

/// The text a panic carried.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
        })
        .unwrap_or_default()
}

/// The instance start of the 2026-11-28 Gate run that nextest killed at 60 s, delayed in the
/// fixture: the wait for the ingress fails at its own deadline, naming its step, the instance's
/// state and the end of its console.
#[test]
fn a_late_ingress_fails_naming_the_step_and_the_instance_states() {
    let deadline = Deadline::after(Duration::from_secs(2));
    let deployed = deploy(&placement(", start_after_ms = \"10000\"", ""));
    let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        until_ingress_answers(&deployed, "pad-0", &deadline)
    }));
    let took = deadline.elapsed();
    let message = match waited {
        Ok(body) => panic!(
            "pad-0's ingress binds 10 s after its start, yet the wait answered {body} after \
             {took:?}"
        ),
        Err(payload) => panic_text(payload.as_ref()),
    };
    assert!(
        took < Duration::from_secs(5),
        "the wait failed after {took:?}: {message}"
    );
    for named in [
        "waiting for pad-0's ingress",
        "pad-0 is Running",
        "start_after_ms: the ingress binds",
    ] {
        assert!(message.contains(named), "{named:?} is not in: {message}");
    }
}

/// Binds `address` from the test, as another process on the host could while an instance has not
/// started serving it; the listener when the bind succeeded. A bind that fails fails with
/// `AddrInUse`: anything else is not the collision the case forces.
fn take(address: SocketAddr) -> Option<std::net::TcpListener> {
    match std::net::TcpListener::bind(address) {
        Ok(taken) => Some(taken),
        Err(error) => {
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::AddrInUse,
                "binding {address}: {error}"
            );
            None
        }
    }
}

/// The state of `instance` in `/api/deployment` now.
fn state_of(control: &Control, instance: &str, deadline: &Deadline) -> String {
    let answered = get(control, &with_token(control, "/api/deployment"), deadline);
    assert_eq!(answered.status, 200, "{}", answered.body);
    let deployment: Value = serde_json::from_str(&answered.body).expect("JSON");
    states(&deployment)
        .into_iter()
        .find(|(id, _)| id == instance)
        .map(|(_, state)| state)
        .unwrap_or_else(|| panic!("{instance} is not listed: {deployment}"))
}

/// story:control-binds-instance-listeners: the port race of the former `free_address`, forced.
/// The test binds pad-0's planned ingress address during pad-0's 1 s start delay; the control
/// process holds that address bound until pad-0 takes the socket, so the bind fails (or, were
/// the address free, succeeds), and in both cases the deployment answers through pad-0's own
/// ingress and pad-0 is `Running`. Replaces
/// `a_taken_ingress_address_fails_naming_the_exit_and_the_bind`, which asserted the race.
#[test]
fn a_taken_ingress_address_still_answers() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement(", start_after_ms = \"1000\"", ""));
    let control = &deployed.control;
    let ingress = control.ingress("pad-0").expect("pad has an ingress");
    let _taken = take(ingress);
    let own = until_ingress_answers(&deployed, "pad-0", &deadline);
    let own: Value = serde_json::from_str(&own).expect("the instance answers JSON");
    assert_eq!(own["rows"][0]["note_id"], "n-1", "{own:#}");
    let state = state_of(control, "pad-0", &deadline);
    assert_eq!(state, "Running", "{}", diagnosis(&deployed, "pad-0"));
}

/// Waits until shelf-0 has counted a `notes.shelf.ShelveNote`, which reaches it only over pad-0's
/// link, in the control process's `/__spindle/metrics`, at most [`STARTUP`] and never past
/// `deadline`.
fn until_shelf_has_shelved(deployed: &Deployed, deadline: &Deadline) {
    let control = &deployed.control;
    let within = deadline.step(STARTUP);
    loop {
        let answered = get(
            control,
            &with_token(control, "/__spindle/metrics"),
            &deadline.step(ANSWER),
        );
        assert_eq!(answered.status, 200, "{}", answered.body);
        if sample_lines(&answered.body).iter().any(|line| {
            of_family(line, "spindle_commands_total")
                && label_value(line, "placement") == Some("shelf-0")
                && command_count(line).is_some_and(|(command, _, value)| {
                    command == "notes.shelf.ShelveNote" && value > 0
                })
        }) {
            return;
        }
        if within.passed() {
            panic!(
                "waiting for shelf-0 to count notes.shelf.ShelveNote: none after {:?} in\n{}\n{}",
                deadline.elapsed(),
                answered.body,
                diagnosis(deployed, "shelf-0")
            );
        }
        within.pause();
    }
}

/// story:control-binds-instance-listeners: the same race on a link address. The test binds
/// shelf-0's planned link address during shelf-0's 1 s start delay; pad-0 still links with
/// shelf-0, its seed note is shelved there, and the deployment answers.
#[test]
fn a_taken_link_address_still_links() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ", start_after_ms = \"1000\""));
    let control = &deployed.control;
    let link = control
        .link_address("shelf-0")
        .expect("shelf-0 has a link address");
    let _taken = take(link);
    until_shelf_has_shelved(&deployed, &deadline);
    until_ingress_answers(&deployed, "pad-0", &deadline);
    for instance in ["pad-0", "shelf-0"] {
        let state = state_of(control, instance, &deadline);
        assert_eq!(state, "Running", "{}", diagnosis(&deployed, instance));
    }
}

#[test]
fn a_view_is_answered_through_the_instance_ingress() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    until_every_instance_is(control, "Running", &deadline);
    let ingress = control
        .ingress("pad-0")
        .expect("pad is reached over the network, so its instance has an ingress");
    assert_eq!(ingress.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    let own_path = "/pad/views/AllNotes";
    let own = until_ingress_answers(&deployed, "pad-0", &deadline);
    let own: Value = serde_json::from_str(&own).expect("the instance answers JSON");
    assert_eq!(own["rows"][0]["note_id"], "n-1", "{own:#}");
    let bare = request(
        ingress,
        "GET",
        own_path,
        &ingress.to_string(),
        &[],
        "",
        &deadline,
    );
    assert_eq!(
        bare.status, 401,
        "the ingress answers without its token: {}",
        bare.body
    );

    let path = with_token(control, "/api/views/pad/notes.pad.AllNotes");
    let answered = get(control, &path, &deadline);
    assert_eq!(answered.status, 200, "{}", answered.body);
    let through: Value = serde_json::from_str(&answered.body).expect("JSON");
    assert_eq!(through, own);

    let address = control.local_addr();
    let host = format!("127.0.0.1:{}", address.port());
    for method in ["POST", "PUT", "DELETE"] {
        let refused = request(address, method, &path, &host, &[], "", &deadline);
        assert_eq!(refused.status, 405, "{method} {path}: {}", refused.body);
    }
    for unknown in [
        "/api/views/pad/notes.pad.NoView",
        "/api/views/nobody/notes.pad.AllNotes",
    ] {
        assert_eq!(
            get(control, &with_token(control, unknown), &deadline).status,
            404
        );
    }
    assert_eq!(get(control, &path, &deadline).body, answered.body);
}

/// A clock the test moves by hand.
struct Manual(std::sync::Mutex<SystemTime>);

impl Manual {
    fn advance(&self, by: Duration) {
        let mut now = self.0.lock().expect("the clock");
        *now += by;
    }
}

impl Clock for Manual {
    fn now(&self) -> SystemTime {
        *self.0.lock().expect("the clock")
    }
}

fn sample(instance: &str, sequence: u64) -> Value {
    serde_json::json!({
        "instance_id": instance,
        "sequence": sequence,
        "at": "2026-11-04T10:00:00Z",
        "period_ms": 1000,
        "counters": [],
        "histograms": [],
        "recent": [],
        "resources": {"cpu_seconds": 0.0, "memory_bytes": 0},
        "dropped_frames": 0
    })
}

#[test]
fn samples_older_than_fifteen_minutes_are_dropped() {
    let period = Duration::from_secs(1);
    let clock = Arc::new(Manual(std::sync::Mutex::new(SystemTime::UNIX_EPOCH)));
    let mut history = History::new(spindle_control::WINDOW, clock.clone());
    assert_eq!(spindle_control::WINDOW, Duration::from_secs(15 * 60));

    history.push("a-0", sample("a-0", 0));
    clock.advance(period);
    history.push("a-0", sample("a-0", 1));
    history.push("b-0", sample("b-0", 0));
    clock.advance(Duration::from_secs(15 * 60));
    history.push("a-0", sample("a-0", 2));

    let held = |history: &History, instance: &str| -> Vec<u64> {
        history
            .samples(instance)
            .iter()
            .map(|sample| sample["sequence"].as_u64().expect("a sequence"))
            .collect()
    };
    assert_eq!(
        held(&history, "a-0"),
        [1, 2],
        "the sample taken 15 minutes and one period before the newest is gone, the one within \
         the window is held"
    );
    assert_eq!(held(&history, "b-0"), [0]);
    clock.advance(period);
    history.push("a-0", sample("a-0", 3));
    assert_eq!(held(&history, "a-0"), [2, 3]);
    assert_eq!(held(&history, "b-0"), Vec::<u64>::new());
}

/// The families the control process writes, `story:control-process-metrics` D2: those a frame
/// feeds; `story:binding-external-timer-durations` D4 adds the delivery and tick lag histograms,
/// `story:deployed-queue-gauges` the four queue gauges.
const FRAMED_FAMILIES: [&str; 21] = [
    "spindle_outbox_envelopes",
    "spindle_outbox_oldest_age_seconds",
    "spindle_binding_unacknowledged_envelopes",
    "spindle_timer_pending_ticks",
    "spindle_commands_total",
    "spindle_command_failures_total",
    "spindle_command_duration_seconds",
    "spindle_command_decision_duration_seconds",
    "spindle_events_appended_total",
    "spindle_bindings_total",
    "spindle_binding_retries_total",
    "spindle_binding_delivery_duration_seconds",
    "spindle_timer_ticks_total",
    "spindle_timer_tick_lag_seconds",
    "spindle_store_rows_written_total",
    "spindle_store_bytes_written_total",
    "spindle_store_read_duration_seconds",
    "spindle_store_append_duration_seconds",
    "spindle_view_reads_total",
    "spindle_view_read_duration_seconds",
    "spindle_view_rows_returned_total",
];

/// The two routes of the deployment's metrics.
const METRICS_ROUTES: [&str; 2] = ["/__spindle/metrics", "/__spindle/metrics/families"];

/// The value of the label `label` in the sample line `line`; `None` where it has none.
fn label_value<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    let open = line.find('{')?;
    let close = line.rfind('}')?;
    let pairs = &line[open + 1..close];
    let start = pairs
        .match_indices(&format!("{label}=\""))
        .map(|(at, _)| at)
        .find(|at| *at == 0 || pairs.as_bytes()[at - 1] == b',')?;
    let rest = &pairs[start + label.len() + 2..];
    rest.find('"').map(|end| &rest[..end])
}

/// The sample lines of the exposition `text`: every line that is neither a comment nor blank.
fn sample_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The family and kind each `# TYPE` line of the exposition `text` names, in order.
fn typed_families(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| line.strip_prefix("# TYPE "))
        .map(|rest| {
            let (name, kind) = rest.split_once(' ').expect("a # TYPE line names a kind");
            (name.to_owned(), kind.to_owned())
        })
        .collect()
}

/// Whether `line` is a sample of the family `family`, not of another family it prefixes.
fn of_family(line: &str, family: &str) -> bool {
    line.strip_prefix(family)
        .is_some_and(|rest| rest.starts_with(['{', ' ']))
}

/// Waits until the control process's `/__spindle/metrics` has a `spindle_commands_total` series
/// of `pad-0`, at most [`STARTUP`] and never past `deadline`; that exposition. Every answer on the
/// way must be `200`.
fn until_pad_has_counted(deployed: &Deployed, deadline: &Deadline) -> String {
    let control = &deployed.control;
    let within = deadline.step(STARTUP);
    loop {
        let answered = get(
            control,
            &with_token(control, "/__spindle/metrics"),
            &deadline.step(ANSWER),
        );
        assert_eq!(
            answered.status, 200,
            "GET /__spindle/metrics: {}",
            answered.body
        );
        if sample_lines(&answered.body).iter().any(|line| {
            of_family(line, "spindle_commands_total")
                && label_value(line, "placement") == Some("pad-0")
        }) {
            return answered.body;
        }
        if within.passed() {
            panic!(
                "waiting for pad-0's spindle_commands_total series: none after {:?} in\n{}\n{}",
                deadline.elapsed(),
                answered.body,
                diagnosis(deployed, "pad-0")
            );
        }
        within.pause();
    }
}

/// story:control-process-metrics: every series names a placed instance, pad-0's seed is counted,
/// and the families are exactly those a frame feeds.
#[test]
fn the_control_process_has_a_series_per_instance() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let text = until_pad_has_counted(&deployed, &deadline);
    let lines = sample_lines(&text);
    assert!(!lines.is_empty(), "{text}");
    for line in &lines {
        let instance = label_value(line, "placement");
        assert!(
            matches!(instance, Some("pad-0" | "shelf-0")),
            "{line} names no placed instance ({instance:?}):\n{text}"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| of_family(line, "spindle_commands_total")
                && label_value(line, "placement") == Some("pad-0")),
        "{text}"
    );
    let typed = typed_families(&text)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<BTreeSet<_>>();
    let framed = FRAMED_FAMILIES
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(typed, framed, "{text}");
    assert!(
        !text.contains("spindle_metrics_series_mode") && !text.contains("spindle_http_"),
        "{text}"
    );
}

/// The `command="<c>",outcome="<o>"` values of a `spindle_commands_total` line, and its value.
fn command_count(line: &str) -> Option<(String, String, u64)> {
    let command = label_value(line, "command")?;
    let outcome = label_value(line, "outcome")?;
    let value = line.rsplit_once(' ')?.1.parse().ok()?;
    Some((command.to_owned(), outcome.to_owned(), value))
}

/// story:control-process-metrics D4: once pad-0's samples hold still, each of its command counts
/// in `/__spindle/metrics` is the counter its last sample carries.
#[test]
fn the_control_counts_equal_the_frames() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    until_pad_has_counted(&deployed, &deadline);
    let mut stream = Stream::open(control, &deadline);
    let within = deadline.step(STARTUP);
    let mut last: Option<Value> = None;
    let steady = loop {
        let message = stream.next(&within).unwrap_or_else(|| {
            panic!(
                "waiting for two equal samples of pad-0: none after {:?}",
                deadline.elapsed()
            )
        });
        if message.event != "sample" || message.data["instance_id"] != "pad-0" {
            continue;
        }
        let counters = message.data["counters"].clone();
        let counted = counters.as_array().is_some_and(|counters| {
            counters.iter().any(|counter| {
                counter["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("command."))
                    && counter["value"].as_u64().unwrap_or(0) > 0
            })
        });
        if counted && last.as_ref() == Some(&counters) {
            break counters;
        }
        last = Some(counters);
    };
    let text = get(
        control,
        &with_token(control, "/__spindle/metrics"),
        &deadline,
    )
    .body;
    let counters = steady
        .as_array()
        .expect("a sample's counters are a list")
        .iter()
        .map(|counter| {
            (
                counter["name"].as_str().unwrap_or_default().to_owned(),
                counter["value"].as_u64().unwrap_or_default(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut compared = 0;
    for line in sample_lines(&text) {
        if !of_family(line, "spindle_commands_total")
            || label_value(line, "placement") != Some("pad-0")
        {
            continue;
        }
        let (command, outcome, value) =
            command_count(line).unwrap_or_else(|| panic!("{line} is a command count"));
        let name = format!("command.{command}.{outcome}");
        assert_eq!(
            counters.get(&name),
            Some(&value),
            "{line}: the sample carries {name} = {:?}\n{counters:#?}",
            counters.get(&name)
        );
        compared += 1;
    }
    assert!(compared > 0, "no command count of pad-0 in\n{text}");
}

/// story:control-process-metrics: both routes need the token, like the API.
#[test]
fn the_control_metrics_need_the_token() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    for route in METRICS_ROUTES {
        let answered = get(control, route, &deadline);
        assert_eq!(answered.status, 401, "{route}: {}", answered.body);
        assert!(!answered.body.contains("pad-0"), "{}", answered.body);
    }
}

/// story:control-process-metrics: both routes check the `Host` header, like the API.
#[test]
fn the_control_metrics_check_the_host() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    let address = control.local_addr();
    let foreign = format!("example.test:{}", address.port());
    for route in METRICS_ROUTES {
        let path = with_token(control, route);
        let answered = request(address, "GET", &path, &foreign, &[], "", &deadline);
        assert_eq!(answered.status, 403, "{route}: {}", answered.body);
        assert!(!answered.body.contains("pad-0"), "{}", answered.body);
    }
}

/// story:control-process-metrics D9: the families answer validates and describes exactly the
/// families of the exposition, with the same kind and `placement` last.
#[test]
fn the_control_families_match_its_exposition() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("", ""));
    let control = &deployed.control;
    let exposition = get(
        control,
        &with_token(control, "/__spindle/metrics"),
        &deadline,
    );
    assert_eq!(exposition.status, 200, "{}", exposition.body);
    let answered = get(
        control,
        &with_token(control, "/__spindle/metrics/families"),
        &deadline,
    );
    assert_eq!(answered.status, 200, "{}", answered.body);
    let families: Value = serde_json::from_str(&answered.body).expect("JSON");
    let errors = validator("MetricFamilies").validate(&families);
    assert!(errors.is_empty(), "{errors:?}\n{families:#}");
    let listed = families["families"]
        .as_array()
        .expect("a list of families")
        .iter()
        .map(|family| {
            let labels = family["labels"].as_array().expect("labels");
            assert_eq!(
                labels.last().and_then(Value::as_str),
                Some("placement"),
                "{family}"
            );
            (
                family["name"].as_str().expect("a name").to_owned(),
                family["kind"].as_str().expect("a kind").to_owned(),
            )
        })
        .collect::<BTreeSet<_>>();
    let typed = typed_families(&exposition.body)
        .into_iter()
        .collect::<BTreeSet<_>>();
    assert!(!typed.is_empty(), "{}", exposition.body);
    assert_eq!(listed, typed, "{}", exposition.body);
}

/// pad-0's setting `queue_reading` (`story:deployed-queue-gauges` D8), sent in place of its host's
/// reading: an outbox of 2 envelopes, the oldest 3 s old, and one unacknowledged envelope each of
/// `shelve-note`, an `at_most_once` binding, and of a binding the specification does not have.
const PAD_READING: &str = r#", queue_reading = '{"outbox":{"envelopes":2,"oldest_age_us":3000000},"unacknowledged":[{"binding":"shelve-note","value":1},{"binding":"no-such-binding","value":1}],"pending_ticks":[]}'"#;

/// The four queue gauges (`story:queue-families`).
const QUEUE_FAMILIES: [&str; 4] = [
    "spindle_outbox_envelopes",
    "spindle_outbox_oldest_age_seconds",
    "spindle_binding_unacknowledged_envelopes",
    "spindle_timer_pending_ticks",
];

/// Waits until the control process's `/__spindle/metrics` holds the sample line `line` and a
/// series of `shelf-0`, at most [`STARTUP`] and never past `deadline`; that exposition.
fn until_metrics_hold(deployed: &Deployed, line: &str, deadline: &Deadline) -> String {
    let control = &deployed.control;
    let within = deadline.step(STARTUP);
    loop {
        let answered = get(
            control,
            &with_token(control, "/__spindle/metrics"),
            &deadline.step(ANSWER),
        );
        assert_eq!(answered.status, 200, "{}", answered.body);
        let lines = sample_lines(&answered.body);
        if lines.contains(&line)
            && lines
                .iter()
                .any(|held| label_value(held, "placement") == Some("shelf-0"))
        {
            return answered.body;
        }
        if within.passed() {
            panic!(
                "waiting for {line} and a series of shelf-0: none after {:?} in\n{}\n{}",
                deadline.elapsed(),
                answered.body,
                diagnosis(deployed, "pad-0")
            );
        }
        within.pause();
    }
}

/// story:deployed-queue-gauges D2, D8: the control process writes a running instance's outbox
/// from its frame's reading, labelled as a served run labels it with `placement` last, and no
/// binding its component may not report: `shelve-note` is `at_most_once` and `no-such-binding`
/// no binding at all. shelf-0, whose own reading never held anything, writes no gauge.
#[test]
fn the_control_process_writes_its_instances_queue_gauges() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement(PAD_READING, ""));
    let text = until_metrics_hold(
        &deployed,
        r#"spindle_outbox_envelopes{component="pad",placement="pad-0"} 2"#,
        &deadline,
    );
    let lines = sample_lines(&text);
    assert!(
        lines
            .contains(&r#"spindle_outbox_oldest_age_seconds{component="pad",placement="pad-0"} 3"#),
        "{text}"
    );
    assert!(
        !text.contains("spindle_binding_unacknowledged_envelopes{"),
        "{text}"
    );
    for line in &lines {
        if QUEUE_FAMILIES.iter().any(|family| of_family(line, family)) {
            assert_eq!(label_value(line, "placement"), Some("pad-0"), "{text}");
        }
    }
}

/// story:deployed-queue-gauges D7, a guard: once pad-0 has exited, the control process still
/// writes its last counts and no longer any queue gauge of it.
#[test]
fn an_exited_instance_writes_no_queue_gauges() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement(
        &format!(r#"{PAD_READING}, exit_after_ms = "1500""#),
        "",
    ));
    let control = &deployed.control;
    let within = deadline.step(STARTUP);
    loop {
        if state_of(control, "pad-0", &deadline.step(ANSWER)) == "Exited" {
            break;
        }
        assert!(
            !within.passed(),
            "waiting for pad-0 to exit after {:?}:\n{}",
            deadline.elapsed(),
            diagnosis(&deployed, "pad-0")
        );
        within.pause();
    }
    let text = get(
        control,
        &with_token(control, "/__spindle/metrics"),
        &deadline.step(ANSWER),
    )
    .body;
    let lines = sample_lines(&text);
    assert!(
        lines
            .iter()
            .any(|line| of_family(line, "spindle_commands_total")
                && label_value(line, "placement") == Some("pad-0")),
        "pad-0 keeps its last counts:\n{text}"
    );
    assert!(
        !lines.iter().any(|line| line.starts_with("spindle_outbox_")),
        "{text}"
    );
}
