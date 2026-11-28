//! Adversary cases for the control process: what a deployment exposes beside the observe API, what
//! the telemetry socket believes, and what a stream opened late is told.
//!
//! Each case deploys the fixture system `tests/fixtures/notes` on the process target with
//! `spindle-control-fixture` instances, through `control.rs`'s `deploy`, and every wait reads the
//! test's one deadline (`deadline.rs`), made at its start.

use std::path::{Path, PathBuf};
use std::time::Duration;

use spindle_control::Control;

use crate::control::{Answered, deploy, request, until_every_instance_is, until_ingress_answers};
use crate::deadline::{ANSWER, Deadline, Lines, send_unix};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn spec() -> PathBuf {
    root().join("tests/fixtures/notes")
}

fn placement(pad: &str, shelf: &str) -> String {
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
settings = {{ {pad} }}

[[instances]]
id = "shelf-0"
component = "shelf"
target = "host"
settings = {{ {shelf} }}
"#
    )
}

fn get(control: &Control, path: &str, deadline: &Deadline) -> Answered {
    let address = control.local_addr();
    let separator = if path.contains('?') { '&' } else { '?' };
    let path = format!("{path}{separator}t={}", control.token());
    request(
        address,
        "GET",
        &path,
        &format!("127.0.0.1:{}", address.port()),
        &[],
        "",
        deadline,
    )
}

fn write_note_route() -> (String, String) {
    let loaded = spindle_spec::load(&spec()).expect("the fixture compiles");
    let surface = spindle_ingress::Surface::new(&loaded.ir, &["pad".to_owned()], None)
        .expect("pad's surface");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "notes.pad.WriteNote")
        .expect("WriteNote is routed");
    (route.method.as_str().to_uppercase(), route.path.clone())
}

/// The control process says it stops DNS rebinding and other local users; a deployment's own
/// instance ingress, started by the same `deploy`, takes a write from a page whose name was
/// rebound to 127.0.0.1, with no token and a foreign `Host`.
#[test]
fn a_deployed_ingress_refuses_a_command_with_a_foreign_host() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement(
        "period_ms = \"200\", seed_note = \"n-1\"",
        "period_ms = \"200\"",
    ));
    let control = &deployed.control;
    until_every_instance_is(control, "Running", &deadline);
    let ingress = control.ingress("pad-0").expect("pad has an ingress");
    until_ingress_answers(&deployed, "pad-0", &deadline);

    let (method, path) = write_note_route();
    let foreign = format!("rebound.example.test:{}", ingress.port());
    let answered = request(
        ingress,
        &method,
        &path,
        &foreign,
        &[("Content-Type", "application/json")],
        r#"{"note_id":"n-planted","text":"from another site"}"#,
        &deadline,
    );
    let view = get(control, "/api/views/pad/notes.pad.AllNotes", &deadline);
    assert!(
        (400..500).contains(&answered.status) && !view.body.contains("n-planted"),
        "{method} {path} with Host {foreign} and no token answered {} {}; the view through \
         control now reads {}",
        answered.status,
        answered.body,
        view.body
    );
}

/// The same ingress empties every store of the instance on `POST /api/reset`, from any Host.
#[test]
fn a_deployed_ingress_refuses_a_reset_with_a_foreign_host() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement(
        "period_ms = \"200\", seed_note = \"n-1\"",
        "period_ms = \"200\"",
    ));
    let control = &deployed.control;
    until_every_instance_is(control, "Running", &deadline);
    let ingress = control.ingress("pad-0").expect("pad has an ingress");
    until_ingress_answers(&deployed, "pad-0", &deadline);

    let foreign = format!("rebound.example.test:{}", ingress.port());
    let answered = request(ingress, "POST", "/api/reset", &foreign, &[], "", &deadline);
    let view = get(control, "/api/views/pad/notes.pad.AllNotes", &deadline);
    assert!(
        (400..500).contains(&answered.status) && view.body.contains("n-1"),
        "POST /api/reset with Host {foreign} and no token answered {} {}; the view through \
         control now reads {}",
        answered.status,
        answered.body,
        view.body
    );
}

/// The socket path, as `Control`'s `Debug` names it.
fn socket_of(control: &Control) -> PathBuf {
    let debug = format!("{control:?}");
    let after = debug
        .split_once("socket: \"")
        .unwrap_or_else(|| panic!("no socket in {debug}"))
        .1;
    PathBuf::from(after.split_once('"').expect("a closing quote").0)
}

/// A connection to the telemetry socket that is not pad-0's sends a frame naming pad-0; the
/// stream publishes it as pad-0's sample.
#[test]
fn a_frame_naming_another_instance_is_not_published_as_its_sample() {
    let deadline = Deadline::start();
    let deployed = deploy(&placement("period_ms = \"200\"", "period_ms = \"200\""));
    let control = &deployed.control;
    until_every_instance_is(control, "Running", &deadline);
    let socket = socket_of(control);

    let address = control.local_addr();
    let raw = format!(
        "GET /api/stream?t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
        control.token(),
        address.port()
    );
    let mut stream = Lines::open(address, raw.as_bytes(), &deadline.step(ANSWER))
        .unwrap_or_else(|error| panic!("opening the stream: {error}"));

    let forged = serde_json::json!({
        "instance_id": "pad-0",
        "sequence": 987_654_321u64,
        "at": "2026-11-05T10:00:00Z",
        "period_ms": 200,
        "counters": [],
        "histograms": [],
        "recent": [],
        "resources": {"cpu_seconds": 0.0, "memory_bytes": 0},
        "dropped_frames": 0
    });
    let _forger = send_unix(
        &socket,
        format!("{forged}\n").as_bytes(),
        &deadline.step(ANSWER),
    )
    .unwrap_or_else(|error| panic!("sending the forged frame to the telemetry socket: {error}"));

    let window = deadline.step(Duration::from_secs(3));
    while let Some(line) = stream.next(&window) {
        if line.starts_with("data: ") && line.contains("987654321") {
            panic!("a frame from a connection that is not pad-0's was published: {line}");
        }
    }
}
