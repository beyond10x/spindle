//! Adversary cases of wave 38, unit U2 (`story:metric-families-route`):
//! `GET /__spindle/metrics/families` driven against the fixture it claims to answer
//! (`ess/fixtures/observe/metrics/families.json`), against the label names the exposition writes on
//! its samples, in both series modes, through the listener and the headerless router, behind the
//! proxy's secret and a bearer-token surface, and at the path forms beside it. A request to it is
//! no scrape: it adds no `spindle_metrics_scrape_duration_seconds` sample and no record.
//!
//! The fixture `tests/fixtures/desk` declares one component, `desk`; `tests/fixtures/adversary-w27-u7`
//! the till's `Post`, reached over the network, used where a sample of every family it reaches
//! must be written.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use ess_compiler::EssIr;
use serde_json::{Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Retries};
use spindle_ingress::{Caller, CallerToken, Listener, Request, SeriesMode, Surface, Unverified};

const ARRIVAL: Duration = Duration::from_secs(10);
const ROUTE: &str = "/__spindle/metrics/families";
const DESK: &str = "desk";
const POST: &str = "ledger.till.Post";
const HEADER: &str = "X-Caller";
const SECRET: &str = "s3cret-proxy";
const SCRAPE_DURATION: &str = "spindle_metrics_scrape_duration_seconds";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn specified() -> Value {
    let path = root().join("ess/fixtures/observe/metrics/families.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn ir(fixture: &str) -> EssIr {
    spindle_spec::load(&fixtures().join(fixture))
        .unwrap_or_else(|error| panic!("{fixture} compiles: {error}"))
        .ir
}

fn in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"families\"\n",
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

fn host(ir: EssIr, state: &tempfile::TempDir) -> Host {
    Host::with_retries(
        ir,
        &in_memory(),
        Arc::new(ManualClock::new()),
        state.path(),
        Retries::Retried,
    )
    .unwrap_or_else(|error| panic!("the host admits the fixture: {error}"))
}

fn state() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory")
}

/// One answer on the wire: its status, its head's fields (names lower-cased) and its body.
struct Wire {
    status: u16,
    fields: BTreeMap<String, String>,
    body: String,
}

/// One `Connection: close` request with the extra header lines `extra`.
fn exchange(address: SocketAddr, method: &str, target: &str, extra: &[(&str, &str)]) -> Wire {
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ARRIVAL))
        .expect("a read timeout");
    let mut head = format!("{method} {target} HTTP/1.1\r\nHost: {address}\r\n");
    for (name, value) in extra {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("Content-Length: 0\r\nConnection: close\r\n\r\n");
    stream
        .write_all(head.as_bytes())
        .expect("the request is written");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read");
    let (head, body) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("a response with a head: {response:?}"));
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    let fields = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    Wire {
        status,
        fields,
        body: body.to_owned(),
    }
}

fn get(path: &str) -> Request {
    Request {
        method: "GET".to_owned(),
        path: path.to_owned(),
        query: String::new(),
        content_type: None,
        body: Vec::new(),
    }
}

/// The desk served by a listener with the host's reader, observing in `mode`.
fn desk_listener(mode: SeriesMode) -> (Listener, Host, tempfile::TempDir) {
    let ir = ir(DESK);
    let surface = Surface::new(&ir, &[DESK.to_owned()], None)
        .expect("the desk surface is served")
        .observing_series(16, mode);
    let state = state();
    let host = host(ir, &state);
    let listener = Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
    (listener, host, state)
}

/// The listener answers `GET` with the specified families as JSON, the same in both series modes
/// and whatever the query (D2, D4), and every other method `405` with `Allow: GET` (D3), `HEAD`
/// among them, as `GET /__spindle/metrics` answers it.
#[test]
fn the_listener_answers_the_specified_families_as_json_in_both_modes() {
    for mode in [SeriesMode::PerCommand, SeriesMode::Aggregated] {
        let (listener, _host, _state) = desk_listener(mode);
        let address = listener.local_addr();
        for target in [ROUTE.to_owned(), format!("{ROUTE}?class=bogus&x")] {
            let wire = exchange(address, "GET", &target, &[]);
            assert_eq!(wire.status, 200, "{mode:?} {target}: {}", wire.body);
            assert_eq!(
                wire.fields.get("content-type").map(String::as_str),
                Some("application/json"),
                "{mode:?} {target}"
            );
            let body: Value = serde_json::from_str(&wire.body)
                .unwrap_or_else(|error| panic!("{error}: {}", wire.body));
            assert_eq!(body, specified(), "{mode:?} {target}");
        }
        for method in ["HEAD", "POST", "OPTIONS", "PATCH"] {
            let metrics = exchange(address, method, "/__spindle/metrics", &[]);
            let wire = exchange(address, method, ROUTE, &[]);
            assert_eq!(wire.status, 405, "{mode:?} {method}: {}", wire.body);
            assert_eq!(
                wire.fields.get("allow").map(String::as_str),
                Some("GET"),
                "{mode:?} {method}"
            );
            assert_eq!(
                (wire.status, wire.fields.get("allow")),
                (metrics.status, metrics.fields.get("allow")),
                "{mode:?} {method}: as the metrics answer it"
            );
        }
    }
}

/// The path forms beside the route: only the exact two segments (the first percent-decoded, as
/// every reserved route's) answer the families; a trailing slash, an encoded later segment, an
/// empty segment and a deeper path answer `404` like their siblings under `/__spindle/metrics`.
#[test]
fn only_the_exact_path_answers_the_families() {
    let (listener, _host, _state) = desk_listener(SeriesMode::PerCommand);
    let address = listener.local_addr();
    let encoded = exchange(address, "GET", "/%5F%5Fspindle/metrics/families", &[]);
    assert_eq!(encoded.status, 200, "{}", encoded.body);
    assert_eq!(
        serde_json::from_str::<Value>(&encoded.body).expect("JSON"),
        specified()
    );
    for (path, sibling) in [
        ("/__spindle/metrics/families/", "/__spindle/metrics/"),
        ("/__spindle/metrics/%66amilies", "/__spindle/%6Detrics"),
        ("/__spindle/metrics%2Ffamilies", "/__spindle/metrics%2F"),
        ("/__spindle//metrics/families", "/__spindle//metrics"),
        ("/__spindle/metrics/families/x", "/__spindle/metrics/x"),
        ("/__spindle/metrics/Families", "/__spindle/Metrics"),
    ] {
        let wire = exchange(address, "GET", path, &[]);
        let beside = exchange(address, "GET", sibling, &[]);
        assert_eq!(wire.status, 404, "{path}: {}", wire.body);
        assert_eq!(beside.status, 404, "{sibling}: {}", beside.body);
    }
    let log = exchange(address, "GET", "/__spindle/requests", &[]);
    let log: Value = serde_json::from_str(&log.body).expect("the log is JSON");
    assert_eq!(log["recorded"], 0, "no reserved path is recorded: {log}");
}

/// A request for the families is no scrape: after two of them, the first scrape writes no
/// `spindle_metrics_scrape_duration_seconds` sample (written from the second scrape on), through
/// the listener's reader and through the headerless router's host.
#[test]
fn the_families_answer_is_no_scrape() {
    let (listener, _host, _state) = desk_listener(SeriesMode::PerCommand);
    let address = listener.local_addr();
    for _ in 0..2 {
        assert_eq!(exchange(address, "GET", ROUTE, &[]).status, 200);
    }
    let first = exchange(address, "GET", "/__spindle/metrics", &[]);
    assert_eq!(first.status, 200, "{}", first.body);
    assert!(
        !first
            .body
            .lines()
            .any(|line| line.starts_with(SCRAPE_DURATION)),
        "the listener counted a families request as a scrape:\n{}",
        first.body
    );

    let ir = ir(DESK);
    let surface = Surface::new(&ir, &[DESK.to_owned()], None)
        .expect("the desk surface is served")
        .observing(16);
    let state = state();
    let mut host = host(ir, &state);
    for _ in 0..2 {
        let answered = spindle_ingress::route(&surface, &mut host, get(ROUTE)).response;
        assert_eq!(answered.status, 200, "{}", answered.body);
        assert!(
            !answered.metrics,
            "the families are JSON, not the exposition"
        );
        assert_eq!(
            serde_json::from_str::<Value>(&answered.body).expect("JSON"),
            specified()
        );
    }
    let first = spindle_ingress::route(&surface, &mut host, get("/__spindle/metrics")).response;
    assert_eq!(first.status, 200, "{}", first.body);
    assert!(
        !first
            .body
            .lines()
            .any(|line| line.starts_with(SCRAPE_DURATION)),
        "the router counted a families request as a scrape:\n{}",
        first.body
    );
}

/// Behind the proxy (D5): without the secret the families answer `403` as every reserved route,
/// with it `200`; and a surface made to require the secret refuses it the same way.
#[test]
fn the_families_answer_the_proxy_secret_alone() {
    let ir = ir(DESK);
    for required in [false, true] {
        let surface = Surface::proving_callers(&ir, &[DESK.to_owned()], None, HEADER, SECRET)
            .expect("the desk surface proves its callers")
            .observing(16);
        let surface = if required {
            surface.requiring_secret()
        } else {
            surface
        };
        let state = state();
        let host = host(ir.clone(), &state);
        let listener =
            Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
        let address = listener.local_addr();
        for path in ["/__spindle/metrics", ROUTE] {
            let refused = exchange(address, "GET", path, &[]);
            assert_eq!(refused.status, 403, "{required} {path}: {}", refused.body);
            let body: Value = serde_json::from_str(&refused.body).expect("JSON");
            assert_eq!(
                body,
                json!({"refused": "not granted", "actor": null}),
                "{path}"
            );
            let wrong = exchange(
                address,
                "GET",
                path,
                &[(Surface::SECRET_HEADER, "not-the-secret")],
            );
            assert_eq!(wrong.status, 403, "{required} {path}: {}", wrong.body);
        }
        let admitted = exchange(address, "GET", ROUTE, &[(Surface::SECRET_HEADER, SECRET)]);
        assert_eq!(admitted.status, 200, "{required}: {}", admitted.body);
        assert_eq!(
            serde_json::from_str::<Value>(&admitted.body).expect("JSON"),
            specified()
        );
    }
}

/// A verifier that would accept any token it were given, mapped to no caller.
struct Accepting;

impl CallerToken for Accepting {
    fn caller(&self, _token: &str) -> Result<Option<Caller>, Unverified> {
        Ok(None)
    }
}

/// A verifier that refuses every token.
struct Refusing;

impl CallerToken for Refusing {
    fn caller(&self, _token: &str) -> Result<Option<Caller>, Unverified> {
        Err(Unverified)
    }
}

/// On a surface verifying bearer tokens the families are no probe: the headerless router refuses
/// them `401`, the listener `401` without a token or with one that does not verify, and `403` with
/// one that maps to no caller, as `GET /__spindle/metrics`.
#[test]
fn the_families_are_no_probe_of_a_token_surface() {
    let ir = ir(DESK);
    let surface = Surface::verifying_tokens(&ir, &[DESK.to_owned()], None, Arc::new(Accepting))
        .expect("the desk surface verifies tokens")
        .observing(16);
    let state = state();
    let mut first = host(ir.clone(), &state);
    let routed = spindle_ingress::route(&surface, &mut first, get(ROUTE)).response;
    assert_eq!(routed.status, 401, "{}", routed.body);

    let listener = Listener::bind_reading(0, surface, first.reader()).expect("the listener binds");
    let address = listener.local_addr();
    for path in ["/__spindle/metrics", ROUTE] {
        let none = exchange(address, "GET", path, &[]);
        assert_eq!(none.status, 401, "{path}: {}", none.body);
        let unmapped = exchange(address, "GET", path, &[("Authorization", "Bearer x.y.z")]);
        assert_eq!(unmapped.status, 403, "{path}: {}", unmapped.body);
    }

    let refusing = Surface::verifying_tokens(&ir, &[DESK.to_owned()], None, Arc::new(Refusing))
        .expect("the desk surface verifies tokens")
        .observing(16);
    let state = self::state();
    let host = host(ir, &state);
    let listener = Listener::bind_reading(0, refusing, host.reader()).expect("the listener binds");
    let wire = exchange(
        listener.local_addr(),
        "GET",
        ROUTE,
        &[("Authorization", "Bearer x.y.z")],
    );
    assert_eq!(wire.status, 401, "{}", wire.body);
}

/// The family a sample line of `exposition` belongs to, among `names`, and its label names in
/// order without `le`.
fn sampled(exposition: &str, names: &[String]) -> Vec<(String, Vec<String>)> {
    exposition
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            // A label value may hold a space (`operation="GET /api/model"`): the value is last.
            let (series, _) = line.rsplit_once(' ').expect("a series and its value");
            let (name, labels) = match series.split_once('{') {
                Some((name, rest)) => (name, rest.trim_end_matches('}')),
                None => (series, ""),
            };
            let family = names
                .iter()
                .find(|family| {
                    name == family.as_str()
                        || ["_bucket", "_sum", "_count"]
                            .iter()
                            .any(|suffix| name == format!("{family}{suffix}"))
                })
                .unwrap_or_else(|| panic!("{line}: no family the route lists"))
                .clone();
            let mut found = Vec::new();
            let mut rest = labels;
            while let Some((label, after)) = rest.split_once("=\"") {
                found.push(label.trim_start_matches(',').to_owned());
                let mut escaped = false;
                let end = after
                    .char_indices()
                    .find(|(_, character)| {
                        let close = *character == '"' && !escaped;
                        escaped = *character == '\\' && !escaped;
                        close
                    })
                    .map(|(at, _)| at)
                    .unwrap_or_else(|| panic!("{line}: an unclosed label value"));
                rest = &after[end + 1..];
            }
            found.retain(|label| label != "le");
            (family, found)
        })
        .collect()
}

/// Every sample the exposition writes, after a command, a read of the model and two scrapes,
/// carries exactly the label names, in order, that the families answer lists for its family, in
/// both series modes: a reader building its queries from the answer selects what is written.
#[test]
fn every_sample_carries_the_labels_its_family_is_answered_with() {
    for mode in [SeriesMode::PerCommand, SeriesMode::Aggregated] {
        let ir = spindle_spec::load(&fixtures().join("adversary-w27-u7"))
            .expect("the fixture compiles")
            .ir;
        let surface = Surface::new(&ir, &["till".to_owned()], None)
            .expect("the till surface is served")
            .with_console(spindle_ingress::HTTP_LOOPBACK)
            .expect("the console is served")
            .observing_series(16, mode);
        let post = surface
            .routes()
            .iter()
            .find(|route| route.operation.name() == POST)
            .expect("the surface serves Post");
        let (method, path) = (post.method.to_string().to_uppercase(), post.path.clone());
        let state = state();
        let mut host = host(ir, &state);
        let listener =
            Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
        let address = listener.local_addr();
        let body = json!({ "entry_id": "entry-1", "amount": 10 }).to_string();
        let asked = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).expect("the listener accepts");
            stream
                .set_read_timeout(Some(ARRIVAL))
                .expect("a read timeout");
            write!(
                stream,
                "{method} {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .expect("the request is written");
            let mut response = String::new();
            stream
                .read_to_string(&mut response)
                .expect("the response is read");
            response
        });
        listener
            .next(ARRIVAL)
            .expect("the post arrives as an exchange")
            .serve(&mut host);
        let posted = asked.join().expect("the request thread ends");
        assert!(posted.starts_with("HTTP/1.1 2"), "{posted}");
        assert_eq!(exchange(address, "GET", "/api/model", &[]).status, 200);
        assert_eq!(
            exchange(address, "GET", "/__spindle/metrics", &[]).status,
            200
        );
        let exposition = exchange(address, "GET", "/__spindle/metrics", &[]);
        assert_eq!(exposition.status, 200, "{}", exposition.body);
        let answered = exchange(address, "GET", ROUTE, &[]);
        let answered: Value = serde_json::from_str(&answered.body).expect("JSON");
        let listed = answered["families"]
            .as_array()
            .expect("families")
            .iter()
            .map(|family| {
                let labels = family["labels"]
                    .as_array()
                    .expect("labels")
                    .iter()
                    .map(|label| label.as_str().expect("a label").to_owned())
                    .collect::<Vec<_>>();
                (family["name"].as_str().expect("a name").to_owned(), labels)
            })
            .collect::<BTreeMap<_, _>>();
        let names = listed.keys().cloned().collect::<Vec<_>>();
        let samples = sampled(&exposition.body, &names);
        let written = samples
            .iter()
            .map(|(family, _)| family.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        for family in [
            "spindle_http_requests_total",
            "spindle_http_request_duration_seconds",
            "spindle_commands_total",
            "spindle_command_duration_seconds",
            SCRAPE_DURATION,
        ] {
            assert!(
                written.contains(family),
                "{mode:?}: {family} is sampled\n{}",
                exposition.body
            );
        }
        for (family, labels) in samples {
            assert_eq!(
                Some(&labels),
                listed.get(&family),
                "{mode:?}: a sample of {family} carries labels the answer does not list"
            );
        }
    }
}
