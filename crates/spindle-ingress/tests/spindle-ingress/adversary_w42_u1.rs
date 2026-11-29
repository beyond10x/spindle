//! Adversary cases of wave 42 unit U1 (`story:view-read-families`): one HTTP view request
//! answered beside the host's thread, through the host's `Reader`, counts as one read.
//!
//! The fixture `tests/fixtures/desk` declares one component, `desk`, reached over the network.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{Listener, Surface};

const COMPONENT: &str = "desk";
const VIEW: &str = "study.desk.AllDesks";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"adversary-w42-u1\"\n",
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

/// One `Connection: close` GET: the status and the body as text. A request handed to the host's
/// thread is never answered here, so it times out after 10 s and fails the case.
fn get(address: SocketAddr, target: &str) -> (u16, String) {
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
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a response without a status: {head}"));
    (status, body.to_owned())
}

/// A view request and the scrape after it, both answered through the `Reader` with the host's
/// thread never serving an exchange: the read counts once as answered, is timed once and returns
/// its two rows, in the host's counters and in the scrape alike.
#[test]
fn a_view_request_answered_by_the_reader_counts_once() {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the desk surface is served")
        .observing(16);
    let path = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == VIEW)
        .expect("the surface serves the view")
        .path
        .clone();
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the desk: {error}"));
    for desk in ["d1", "d2"] {
        let mut input = serde_json::Map::new();
        input.insert("desk_id".to_owned(), Value::from(desk));
        input.insert("holder".to_owned(), Value::from("Ada"));
        host.submit("study.desk.OpenDesk", input)
            .unwrap_or_else(|error| panic!("{desk} opens: {error}"));
    }
    assert!(
        host.reader().reads(VIEW),
        "the memory store gives a reading handle"
    );
    let listener = Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
    let address = listener.local_addr();

    let (status, body) = get(address, &path);
    assert_eq!(status, 200, "{body}");
    let (status, metrics) = get(address, "/__spindle/metrics");
    assert_eq!(status, 200, "{metrics}");

    let counters = host.counters(COMPONENT).expect("the desk runs");
    assert_eq!(counters.value(&format!("view.{VIEW}.answered")), Some(1));
    assert_eq!(counters.value(&format!("view.{VIEW}.refused")), Some(0));
    assert_eq!(
        counters.value(&format!("view.{VIEW}.rows_returned")),
        Some(2)
    );
    let timed: u64 = counters
        .histogram(&format!("view.{VIEW}.duration_us"))
        .expect("the read histogram")
        .counts
        .iter()
        .sum();
    assert_eq!(timed, 1);
    let labels =
        format!("component=\"{COMPONENT}\",domain=\"study.desk\",kind=\"view\",name=\"{VIEW}\"");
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
    drop(listener);
}
