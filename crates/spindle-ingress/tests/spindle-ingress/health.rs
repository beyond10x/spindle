//! A listener's liveness route (`story:health-and-graceful-drain`): `GET /__spindle/live` answers
//! `200` while the caller's thread holds a request it took or asks for requests
//! ([`Listener::next`]) within the listener's bound and `503` once it has done neither, with or
//! without a recorder, on the listener's own thread. On a surface whose requests prove their
//! caller it and `GET /__spindle/ready` answer without the proxy's secret, and `GET /livez` and
//! `GET /readyz` answer as aliases of the two (`story:probes-answer-without-a-caller`).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{HTTP_LOOPBACK, Listener, Request, Surface, SurfaceError};

/// How long one exchange may take.
const ANSWER: Duration = Duration::from_secs(10);
/// The liveness bound the tests give the listener.
const BOUND: Duration = Duration::from_millis(300);
const HEADER: &str = "X-Spindle-Caller";
const SECRET: &str = "health-proxy-secret-7e2a";

fn desk() -> spindle_spec::EssIr {
    let fixtures: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    spindle_spec::load(&fixtures.join("desk"))
        .expect("the desk fixture compiles")
        .ir
}

fn surface() -> Surface {
    Surface::new(&desk(), &["desk".to_owned()], None)
        .and_then(|surface| surface.with_console(HTTP_LOOPBACK))
        .unwrap_or_else(|refused| panic!("the desk surface is served: {refused}"))
}

/// `GET <path>` on its own connection, with `headers`: the status and the body.
fn get(address: SocketAddr, path: &str, headers: &[(&str, &str)]) -> (u16, String) {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{extra}\r\n"
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .expect("the answer is read before the timeout");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("an answer with a head: {answer:?}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    (status, body.to_owned())
}

/// `GET /__spindle/live`: the status and the JSON body.
fn live(address: SocketAddr, headers: &[(&str, &str)]) -> (u16, Value) {
    let (status, body) = get(address, "/__spindle/live", headers);
    let body = serde_json::from_str(&body).unwrap_or_else(|error| panic!("{error}: {body:?}"));
    (status, body)
}

/// Right after the caller asked for a request the route answers `200`; once the caller has not
/// asked for longer than the bound, `503`; once it asks again, `200` again.
#[test]
fn liveness_answers_200_while_the_host_answers() {
    let listener = Listener::bind(0, surface())
        .expect("the listener binds")
        .live_within(BOUND);
    let address = listener.local_addr();
    assert!(listener.next(Duration::ZERO).is_none());
    let (status, body) = live(address, &[]);
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["live"], true, "{body}");
    assert_eq!(body["bound_ms"], 300, "{body}");

    std::thread::sleep(BOUND * 2);
    let (status, body) = live(address, &[]);
    assert_eq!(
        status, 503,
        "the caller asked nothing for twice the bound: {body}"
    );
    assert_eq!(body["live"], false, "{body}");
    assert!(
        body["idle_ms"].as_u64().is_some_and(|idle| idle >= 300),
        "{body}"
    );

    assert!(listener.next(Duration::from_millis(10)).is_none());
    let (status, body) = live(address, &[]);
    assert_eq!(status, 200, "the caller asks again: {body}");
}

/// While the caller holds a request it took from [`Listener::next`], answering it past the bound,
/// the route answers `200`, as a command held by an external call or a reset seeding again does;
/// once the caller has asked again, holding none, and then stays silent past the bound, `503`.
#[test]
fn liveness_holds_while_a_taken_request_is_answered() {
    let listener = Listener::bind(0, surface())
        .expect("the listener binds")
        .live_within(BOUND);
    let address = listener.local_addr();
    let client = std::thread::spawn(move || {
        let mut stream =
            TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
        stream
            .set_read_timeout(Some(ANSWER))
            .expect("a read timeout");
        write!(
            stream,
            "POST /api/reset HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
             Content-Length: 0\r\n\r\n"
        )
        .expect("the reset is written");
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
    });
    let exchange = listener.next(ANSWER).expect("the reset is handed over");
    std::thread::sleep(BOUND * 2);
    let (status, body) = live(address, &[]);
    assert_eq!(status, 200, "a request held past the bound: {body}");
    assert_eq!(body["live"], true, "{body}");
    exchange.respond(spindle_ingress::Answer::refusal(
        400,
        "answered by the test",
    ));
    client.join().expect("the client ends");

    assert!(listener.next(Duration::ZERO).is_none());
    std::thread::sleep(BOUND * 2);
    let (status, body) = live(address, &[]);
    assert_eq!(status, 503, "idle and silent past the bound: {body}");
}

/// A listener standing by for another process's lease (`story:several-writers-one-postgres`),
/// bound before any host exists: `GET /__spindle/live` answers `200` while its caller polls,
/// `GET /__spindle/ready` `503` with `standby: true`, and every other request `503` at once,
/// none of them handed to the caller.
#[test]
fn a_standby_reads_not_ready() {
    let listener =
        Listener::bind_standing_by_on(std::net::Ipv4Addr::LOCALHOST.into(), 0, surface(), None)
            .expect("the listener binds")
            .live_within(BOUND);
    let address = listener.local_addr();
    assert!(listener.next(Duration::ZERO).is_none());
    let (status, body) = live(address, &[]);
    assert_eq!(status, 200, "a standby polling is live: {body}");
    let (status, body) = get(address, "/__spindle/ready", &[]);
    let body: Value = serde_json::from_str(&body).unwrap_or_else(|error| panic!("{error}: {body}"));
    assert_eq!(status, 503, "a standby is not ready: {body}");
    assert_eq!(
        body,
        serde_json::json!({"ready": false, "seed": "none", "stopping": false, "standby": true})
    );
    for (method, path) in [("GET", "/api/model"), ("POST", "/api/reset")] {
        let mut stream =
            TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
        stream
            .set_read_timeout(Some(ANSWER))
            .expect("a read timeout");
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
             Content-Length: 0\r\n\r\n"
        )
        .expect("the request is written");
        let mut answer = String::new();
        stream
            .read_to_string(&mut answer)
            .expect("the answer is read before the timeout");
        assert!(
            answer.starts_with("HTTP/1.1 503"),
            "{method} {path} on a standby: {answer}"
        );
        assert!(answer.contains("standby"), "{method} {path}: {answer}");
    }
    assert!(
        listener.next(Duration::ZERO).is_none(),
        "no request reaches the standby's caller"
    );
}

/// A guarded listener of a run that waits for its links (`story:run-one-component`): from its
/// first request `GET /__spindle/ready` answers `503` with `linking: true`, while a request for a
/// route is handed to the caller, not refused; once the links are up ([`Listener::linked`]) it
/// answers `200` without `linking`.
#[test]
fn a_linking_listener_reads_not_ready_until_linked() {
    const TOKEN: &str = "health-linking-token";
    let socket = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let listener =
        Listener::serve_guarded_linking(socket, surface(), TOKEN).expect("the listener serves");
    let address = listener.local_addr();
    let bearer = format!("Bearer {TOKEN}");
    let headers = [("Authorization", bearer.as_str())];
    let ready = |headers: &[(&str, &str)]| {
        let (status, body) = get(address, "/__spindle/ready", headers);
        let body: Value =
            serde_json::from_str(&body).unwrap_or_else(|error| panic!("{error}: {body}"));
        (status, body)
    };
    let (status, body) = ready(&headers);
    assert_eq!(status, 503, "a run linking is not ready: {body}");
    assert_eq!(
        body,
        serde_json::json!({"ready": false, "seed": "none", "stopping": false, "linking": true})
    );
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    write!(
        stream,
        "GET /api/model HTTP/1.1\r\nHost: {address}\r\nAuthorization: {bearer}\r\n\
         Connection: close\r\n\r\n"
    )
    .expect("the request is written");
    assert!(
        listener.next(ANSWER).is_some(),
        "a request reaches the caller while the run links"
    );
    listener.linked();
    let (status, body) = ready(&headers);
    assert_eq!(status, 200, "linked: {body}");
    assert_eq!(
        body,
        serde_json::json!({"ready": true, "seed": "none", "stopping": false})
    );
}

/// The route answers on a surface that records nothing, whose other `/__spindle/` paths answer
/// `404`; on one whose requests prove their caller it answers `200` without the proxy's secret and
/// with it (`story:probes-answer-without-a-caller`).
#[test]
fn the_liveness_route_needs_no_observe() {
    let listener = Listener::bind(0, surface()).expect("the listener binds");
    let address = listener.local_addr();
    let (status, body) = live(address, &[]);
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["live"], true, "{body}");
    let (status, _) = get(address, "/__spindle/requests", &[]);
    assert_eq!(status, 404, "the surface records nothing");

    let proving = Surface::proving_callers(&desk(), &["desk".to_owned()], None, HEADER, SECRET)
        .expect("the desk surface proves its callers");
    let listener = Listener::bind(0, proving).expect("the listener binds");
    let address = listener.local_addr();
    let (status, body) = live(address, &[]);
    assert_eq!(status, 200, "without the proxy's secret: {body}");
    assert_eq!(body["live"], true, "{body}");
    let (status, body) = live(address, &[(Surface::SECRET_HEADER, SECRET)]);
    assert_eq!(status, 200, "with the proxy's secret: {body}");
}

/// `method` `path` on its own connection, without a body: the whole answer as text.
fn send(address: SocketAddr, method: &str, path: &str) -> String {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
         Content-Length: 0\r\n\r\n"
    )
    .expect("the request is written");
    let mut answer = String::new();
    stream
        .read_to_string(&mut answer)
        .expect("the answer is read before the timeout");
    answer
}

/// The keys of a JSON object, sorted.
fn keys(body: &Value) -> Vec<String> {
    let mut keys: Vec<String> = body
        .as_object()
        .unwrap_or_else(|| panic!("an object: {body}"))
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

/// `the_probe_aliases_answer_as_their_routes`: `GET /livez` and `GET /readyz` answer the status
/// and the body shape of `/__spindle/live` and `/__spindle/ready`, `/readyz` `503` once the
/// listener is stopping; `POST /livez` answers `405` with `Allow: GET`; `/livez/`, `/livez/x` and
/// `/LIVEZ` are no aliases and answer `404` on a surface with no route there.
#[test]
fn the_probe_aliases_answer_as_their_routes() {
    let listener = Listener::bind(0, surface()).expect("the listener binds");
    let address = listener.local_addr();
    for (alias, route) in [
        ("/livez", "/__spindle/live"),
        ("/readyz", "/__spindle/ready"),
    ] {
        let (status, body) = get(address, alias, &[]);
        let body: Value =
            serde_json::from_str(&body).unwrap_or_else(|error| panic!("{alias}: {error}: {body}"));
        let (expected, routed) = get(address, route, &[]);
        let routed: Value =
            serde_json::from_str(&routed).unwrap_or_else(|error| panic!("{route}: {error}"));
        assert_eq!(status, 200, "{alias}: {body}");
        assert_eq!(status, expected, "{alias} answers as {route}: {body}");
        assert_eq!(
            keys(&body),
            keys(&routed),
            "{alias} as {route}: {body} {routed}"
        );
    }
    let (_, readyz) = get(address, "/readyz", &[]);
    let readyz: Value = serde_json::from_str(&readyz).expect("readiness is JSON");
    assert_eq!(readyz["ready"], true, "{readyz}");

    listener
        .stopping()
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let (status, body) = get(address, "/readyz", &[]);
    assert_eq!(status, 503, "a stopping listener is not ready: {body}");
    let body: Value = serde_json::from_str(&body).expect("readiness is JSON");
    assert_eq!(body["stopping"], true, "{body}");
    assert_eq!(body["ready"], false, "{body}");
    listener
        .stopping()
        .store(false, std::sync::atomic::Ordering::SeqCst);

    let answer = send(address, "POST", "/livez");
    assert!(answer.starts_with("HTTP/1.1 405"), "POST /livez: {answer}");
    assert!(
        answer
            .lines()
            .any(|line| line.eq_ignore_ascii_case("allow: GET")),
        "POST /livez answers Allow: GET: {answer}"
    );
    for path in ["/livez/", "/livez/x", "/LIVEZ", "/readyz/", "/READYZ"] {
        let (status, body) = get(address, path, &[]);
        assert_eq!(status, 404, "{path} is no alias: {body}");
    }
}

/// `a_probe_alias_is_neither_recorded_nor_counted`: on an observing surface `GET /livez` and
/// `GET /readyz` leave the totals of `/__spindle/requests` as they were.
#[test]
fn a_probe_alias_is_neither_recorded_nor_counted() {
    let observing = surface().observing(16);
    let listener = Listener::bind(0, observing).expect("the listener binds");
    let address = listener.local_addr();
    let log = || {
        let (status, body) = get(address, "/__spindle/requests", &[]);
        assert_eq!(status, 200, "{body}");
        serde_json::from_str::<Value>(&body).unwrap_or_else(|error| panic!("{error}: {body}"))
    };
    let before = log();
    for alias in ["/livez", "/readyz", "/livez", "/readyz"] {
        let (status, body) = get(address, alias, &[]);
        assert_eq!(status, 200, "{alias}: {body}");
    }
    let after = log();
    assert_eq!(after["totals"], before["totals"], "{before} {after}");
    assert_eq!(after["recorded"], before["recorded"], "{before} {after}");
    let (status, _) = get(address, "/no/route", &[]);
    assert_eq!(status, 404, "an unrouted path");
    let counted = log();
    assert_ne!(
        counted["totals"], after["totals"],
        "an unrouted path is counted, so the log counts: {counted}"
    );
}

/// `a_binding_route_at_a_probe_alias_is_refused`: a binding that serves `GET /livez` or
/// `GET /readyz` is refused [`SurfaceError::Reserved`], its text naming that path.
#[test]
fn a_binding_route_at_a_probe_alias_is_refused() {
    let desk = desk();
    for alias in ["/livez", "/readyz"] {
        let text = format!(
            "type: ess-http/1
specification:
  system: study
  version: v1
  source_digest: sha256:{}
routes:
  - view: study.desk.AllDesks
    method: get
    path: {alias}
",
            desk.source_digest()
        );
        let spec = ess_http::HttpSpec::from_yaml(&text).expect("the binding parses");
        let http = ess_http::compile(&spec, &desk, &ess_gen::http::derived(&desk))
            .unwrap_or_else(|refused| panic!("ESS compiles the binding at {alias}: {refused}"));
        let binding = ess_gen::http::Binding::new(http)
            .unwrap_or_else(|refused| panic!("the binding at {alias} is servable: {refused}"));
        let refused = Surface::new(&desk, &["desk".to_owned()], Some(&binding))
            .expect_err("a route at a probe alias is refused");
        assert!(
            matches!(&refused, SurfaceError::Reserved { path, .. } if path == alias),
            "{alias}: {refused:?}"
        );
        let text = refused.to_string();
        assert!(text.contains(alias), "{alias}: {text}");
        assert!(!text.contains("under /__spindle/"), "{alias}: {text}");
    }
}

fn in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"health\"\n",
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

/// `the_in_process_route_refuses_the_probes_on_a_proving_surface`: [`spindle_ingress::route`]
/// on a surface made `proving_callers` answers `/livez`, `/readyz`, `/__spindle/live` and
/// `/__spindle/ready` `403` "not granted" naming no actor: a [`Request`] carries no header, so
/// neither a caller nor the proxy's secret.
#[test]
fn the_in_process_route_refuses_the_probes_on_a_proving_surface() {
    let ir = desk();
    let proving = Surface::proving_callers(&ir, &["desk".to_owned()], None, HEADER, SECRET)
        .expect("the desk surface proves its callers");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let mut host = Host::new(ir, &in_memory(), Arc::new(ManualClock::new()), state.path())
        .unwrap_or_else(|error| panic!("the host admits the desk: {error}"));
    for path in ["/livez", "/readyz", "/__spindle/live", "/__spindle/ready"] {
        let routed = spindle_ingress::route(
            &proving,
            &mut host,
            Request {
                method: "GET".to_owned(),
                path: path.to_owned(),
                query: String::new(),
                content_type: None,
                body: Vec::new(),
            },
        );
        assert_eq!(routed.response.status, 403, "{path}: {:?}", routed.response);
        let body: Value = serde_json::from_str(&routed.response.body)
            .unwrap_or_else(|error| panic!("{path}: {error}: {:?}", routed.response));
        assert_eq!(
            body,
            serde_json::json!({"refused": "not granted", "actor": null}),
            "{path}"
        );
    }
}
