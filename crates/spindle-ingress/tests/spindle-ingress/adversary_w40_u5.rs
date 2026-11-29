//! Adversary cases of wave 40, unit U5 (`story:request-histogram-operation-labels`): the request
//! histogram's `domain`, `kind` and `name` driven against the request counter that counts the
//! same requests, for requests the unit's own tests do not send: one routed and refused before
//! its operation runs (`413`), one to a path whose method is wrong (`405`), one unrouted, one to
//! the console and one view read; and the same requests under `--observe-series aggregated`.
//!
//! The fixture `tests/fixtures/desk` serves `study.desk`; the listener answers the view, the
//! console and the scrape on its reader, so no exchange is served by hand.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{Listener, SeriesMode, Surface};

const COMPONENT: &str = "desk";
const ARRIVAL: Duration = Duration::from_secs(10);
const HISTOGRAM: &str = "spindle_http_request_duration_seconds_count";
const COUNTER: &str = "spindle_http_requests_total";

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

/// `head` written as is, then `Connection: close`: the status and the body.
fn raw(address: SocketAddr, head: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ARRIVAL))
        .expect("a read timeout");
    write!(stream, "{head}Host: {address}\r\nConnection: close\r\n\r\n")
        .expect("the request is written");
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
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

fn get(address: SocketAddr, target: &str) -> (u16, String) {
    raw(
        address,
        &format!("GET {target} HTTP/1.1\r\nContent-Length: 0\r\n"),
    )
}

/// The label pairs of every sample line of `family` (its full sample name) in `metrics`.
fn samples(metrics: &str, family: &str) -> Vec<(BTreeMap<String, String>, f64)> {
    metrics
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix(family)?.strip_prefix('{')?;
            let (inside, value) = rest.rsplit_once("} ")?;
            let mut labels = BTreeMap::new();
            let mut left = inside;
            while let Some((name, after)) = left.split_once("=\"") {
                let end = after.find('"')?;
                labels.insert(
                    name.trim_start_matches(',').to_owned(),
                    after[..end].to_owned(),
                );
                left = &after[end + 1..];
            }
            Some((labels, value.parse().ok()?))
        })
        .collect()
}

/// The five requests every case sends, answered on the listener's threads: the view read,
/// `OpenDesk` announcing a body over the limit (`413`, refused before its body is read), the
/// view's path with `DELETE` (`405`), a path no route has (`404`) and `GET /api/model`; then
/// the scrape. Returns the exposition, the view's route and the command's route.
fn scraped(series: SeriesMode) -> (String, (String, String), (String, String)) {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the desk surface is served")
        .with_console(spindle_ingress::HTTP_LOOPBACK)
        .expect("the console is served")
        .observing_series(16, series);
    let find = |name: &str| {
        let route = surface
            .routes()
            .iter()
            .find(|route| route.operation.name() == name)
            .unwrap_or_else(|| panic!("the surface serves {name}"));
        (route.method.to_string().to_uppercase(), route.path.clone())
    };
    let view = find("study.desk.AllDesks");
    let open = find("study.desk.OpenDesk");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the desk: {error}"));
    let listener = Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
    let address = listener.local_addr();

    let (status, body) = get(address, &view.1);
    assert_eq!(status, 200, "{body}");
    let open_target = open.1.replace("{desk_id}", "d1");
    let (status, body) = raw(
        address,
        &format!(
            "{} {open_target} HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            open.0,
            spindle_ingress::BODY_LIMIT + 1
        ),
    );
    assert_eq!(status, 413, "{body}");
    let (status, body) = raw(
        address,
        &format!("DELETE {} HTTP/1.1\r\nContent-Length: 0\r\n", view.1),
    );
    assert_eq!(status, 405, "{body}");
    let (status, body) = get(address, "/no/such/route");
    assert_eq!(status, 404, "{body}");
    let (status, body) = get(address, "/api/model");
    assert_eq!(status, 200, "{body}");

    let (status, metrics) = get(address, "/__spindle/metrics");
    assert_eq!(status, 200, "{metrics}");
    drop(listener);
    drop(host);
    (metrics, view, open)
}

/// Each request's histogram series, keyed by `method`, `route` and `kind`, as the counter keys
/// the same request: the histogram's `name` is the counter's `operation` for a command or view,
/// its `domain` the part of that name before its local name, and both empty for a console or
/// unrouted request. The counts match key by key.
#[test]
fn adversary_the_histogram_names_what_the_counter_names_for_every_answer() {
    let (metrics, view, open) = scraped(SeriesMode::PerCommand);
    let key = |labels: &BTreeMap<String, String>| {
        (
            labels["method"].clone(),
            labels["route"].clone(),
            labels["kind"].clone(),
        )
    };
    let mut counted: BTreeMap<_, (String, f64)> = BTreeMap::new();
    for (labels, value) in samples(&metrics, COUNTER) {
        let entry = counted
            .entry(key(&labels))
            .or_insert_with(|| (labels["operation"].clone(), 0.0));
        entry.1 += value;
    }
    let mut timed: BTreeMap<_, (String, String, f64)> = BTreeMap::new();
    for (labels, value) in samples(&metrics, HISTOGRAM) {
        let names = labels.keys().cloned().collect::<Vec<_>>();
        assert_eq!(
            names,
            ["domain", "kind", "method", "name", "route"],
            "{labels:?}"
        );
        let entry = timed
            .entry(key(&labels))
            .or_insert_with(|| (labels["domain"].clone(), labels["name"].clone(), 0.0));
        entry.2 += value;
    }
    assert_eq!(
        counted.keys().collect::<Vec<_>>(),
        timed.keys().collect::<Vec<_>>(),
        "{metrics}"
    );
    for (at, (operation, count)) in &counted {
        let (domain, name, timed_count) = &timed[at];
        assert_eq!(count, timed_count, "{at:?}\n{metrics}");
        match at.2.as_str() {
            "command" | "view" => {
                assert_eq!(name, operation, "{at:?}");
                let local = name
                    .strip_prefix(&format!("{domain}."))
                    .unwrap_or_else(|| panic!("{name} is not under {domain}"));
                assert!(!local.contains('.'), "{name} under {domain}");
            }
            _ => {
                assert_eq!(domain, "", "{at:?}");
                assert_eq!(name, "", "{at:?}");
            }
        }
    }
    let refused = format!(
        "{HISTOGRAM}{{method=\"{}\",route=\"{}\",domain=\"study.desk\",kind=\"command\",name=\"study.desk.OpenDesk\"}} 1",
        open.0, open.1
    );
    assert!(
        metrics.lines().any(|line| line == refused),
        "no {refused}:\n{metrics}"
    );
    let read = format!(
        "{HISTOGRAM}{{method=\"GET\",route=\"{}\",domain=\"study.desk\",kind=\"view\",name=\"study.desk.AllDesks\"}} 1",
        view.1
    );
    assert!(
        metrics.lines().any(|line| line == read),
        "no {read}:\n{metrics}"
    );
    for line in [
        format!("{HISTOGRAM}{{method=\"DELETE\",route=\"\",domain=\"\",kind=\"\",name=\"\"}} 1"),
        format!("{HISTOGRAM}{{method=\"GET\",route=\"\",domain=\"\",kind=\"\",name=\"\"}} 1"),
        format!(
            "{HISTOGRAM}{{method=\"GET\",route=\"/api/model\",domain=\"\",kind=\"console\",name=\"\"}} 1"
        ),
    ] {
        assert!(
            metrics.lines().any(|seen| seen == line),
            "no {line}:\n{metrics}"
        );
    }
}

/// `--observe-series aggregated`: the histogram writes `route`, `domain` and `name` empty and
/// keeps `method` and `kind`, so the same five requests fall into one series per method and
/// kind, and the counts add up to the per-command run's.
#[test]
fn adversary_an_aggregated_histogram_keeps_method_and_kind_only() {
    let (metrics, _, open) = scraped(SeriesMode::Aggregated);
    let mut seen = BTreeMap::new();
    for (labels, value) in samples(&metrics, HISTOGRAM) {
        assert_eq!(labels["route"], "", "{labels:?}");
        assert_eq!(labels["domain"], "", "{labels:?}");
        assert_eq!(labels["name"], "", "{labels:?}");
        let before = seen.insert((labels["method"].clone(), labels["kind"].clone()), value);
        assert_eq!(before, None, "one series per method and kind:\n{metrics}");
    }
    let expected = BTreeMap::from([
        (("DELETE".to_owned(), String::new()), 1.0),
        (("GET".to_owned(), String::new()), 1.0),
        (("GET".to_owned(), "console".to_owned()), 1.0),
        (("GET".to_owned(), "view".to_owned()), 1.0),
        ((open.0, "command".to_owned()), 1.0),
    ]);
    assert_eq!(seen, expected, "{metrics}");
}
