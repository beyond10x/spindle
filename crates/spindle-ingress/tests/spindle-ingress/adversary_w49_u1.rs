//! Adversary cases of wave 49 unit U1 (`story:probes-answer-without-a-caller`): the probes
//! `/__spindle/live` and `/__spindle/ready`, and their aliases `/livez` and `/readyz`, answer
//! without the proxy's secret; every other path keeps its guard.
//!
//! The unit's own cases ask the aliases on a loopback surface that does not require the secret on
//! every request, and the spellings next to an alias only on a surface with no caller. These ask
//! them on the form a run off loopback serves ([`Surface::requiring_secret`]): every spelling that
//! decodes, normalises or prefixes to a probe without being one is refused as any other path
//! without the secret, a probe answers the same with the secret or without it, and none of them is
//! recorded or counted. A templated route at the root no longer takes an alias as its value
//! (D3), which no case of the unit asks.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use spindle_ingress::{Listener, Reserved, Resolved, Surface};

const ANSWER: Duration = Duration::from_secs(10);
const HEADER: &str = "X-Spindle-Caller";
const SECRET: &str = "w49-u1-proxy-secret-5b0d";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The desk surface proving its callers and requiring the proxy's secret on every request, as a
/// run off loopback serves it, recording.
fn exposed() -> Surface {
    let ir = spindle_spec::load(&fixtures().join("desk"))
        .expect("the desk fixture compiles")
        .ir;
    Surface::proving_callers(&ir, &["desk".to_owned()], None, HEADER, SECRET)
        .expect("the desk surface proves its callers")
        .requiring_secret()
        .observing(16)
}

/// One answer: status, the head's lines (lowercase names) and the body.
struct Answered {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answered {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|error| panic!("{error}: {:?}", self.body))
    }
}

/// `method target` on its own connection, with `headers`, no body.
fn ask(address: SocketAddr, method: &str, target: &str, headers: &[(&str, &str)]) -> Answered {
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
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
         Content-Length: 0\r\n{extra}\r\n"
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .expect("the answer is read before the timeout");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("{method} {target}: an answer with a head: {answer:?}"));
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("{method} {target}: a status line: {head:?}"));
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    Answered {
        status,
        headers,
        body: body.to_owned(),
    }
}

/// Every spelling next to a probe that is not one, and every other reserved, console or model
/// path, is refused `403` "not granted" naming no actor without the proxy's secret, on the form a
/// run off loopback serves: dot segments, a double or trailing slash, another case, an encoded
/// slash, a parameter, a trailing byte, a probe as a prefix and a probe under another segment.
#[test]
fn no_spelling_beside_a_probe_passes_without_the_secret() {
    let listener = Listener::bind(0, exposed()).expect("the listener binds");
    let address = listener.local_addr();
    let refused = json!({"refused": "not granted", "actor": null});
    for target in [
        "/livez/",
        "/livez/x",
        "/livez/.",
        "/livez/..",
        "/livez/../__spindle/seed",
        "/livez%2F..%2F__spindle%2Fseed",
        "/livez%2F",
        "/livez;x",
        "/livez%20",
        "/livez%00",
        "/livezz",
        "/LIVEZ",
        "/Livez",
        "/%4Civez",
        "//livez",
        "/./livez",
        "/x/livez",
        "/readyz/",
        "/readyz/x",
        "/READYZ",
        "/__spindle/live/",
        "/__spindle/live/x",
        "/__spindle/live/../seed",
        "/__spindle/live/..%2Fseed",
        "/__spindle//live",
        "/__spindle/LIVE",
        "/__spindle/%6Cive",
        "/__spindle/ready/../requests",
        "/__spindle/livez",
        "/__spindle/seed",
        "/__spindle/seed?x=/livez",
        "/%5F%5Fspindle/seed",
        "/__spindle/requests",
        "/__spindle/metrics",
        "/__spindle/topology",
        "/__spindle/ui/",
        "/__spindle",
        "/api/model",
        "/",
    ] {
        let answered = ask(address, "GET", target, &[]);
        assert_eq!(
            answered.status, 403,
            "GET {target} without the secret: {}",
            answered.body
        );
        assert_eq!(answered.json(), refused, "GET {target} without the secret");
        let wrong = ask(
            address,
            "GET",
            target,
            &[(Surface::SECRET_HEADER, "not-it")],
        );
        assert_eq!(
            wrong.status, 403,
            "GET {target} with a wrong secret: {}",
            wrong.body
        );
    }
}

/// The probes, under every spelling that is one, answer without the secret on the form a run off
/// loopback serves exactly as with it: the same status, the same header names and content type,
/// and a body of the same keys; a probe's answer carries nothing of the request. Any other method
/// answers `405` with `Allow: GET`, never the seed or another route.
#[test]
fn a_probe_without_the_secret_answers_as_with_it() {
    let listener = Listener::bind(0, exposed()).expect("the listener binds");
    let address = listener.local_addr();
    let keys = |body: &Value| -> Vec<String> {
        let mut keys: Vec<String> = body
            .as_object()
            .unwrap_or_else(|| panic!("an object: {body}"))
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    };
    let names = |answered: &Answered| -> Vec<String> {
        let mut names: Vec<String> = answered
            .headers
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| name != "date")
            .collect();
        names.sort();
        names
    };
    for (target, shape) in [
        ("/livez", "live"),
        ("/readyz", "ready"),
        ("/__spindle/live", "live"),
        ("/__spindle/ready", "ready"),
        ("/%6Civez", "live"),
        ("/%72eadyz", "ready"),
        ("/%5F%5Fspindle/live", "live"),
        ("/livez?x=1", "live"),
        ("/readyz?t=1&class=served", "ready"),
    ] {
        let without = ask(address, "GET", target, &[(HEADER, "member:root")]);
        let with = ask(
            address,
            "GET",
            target,
            &[(Surface::SECRET_HEADER, SECRET), (HEADER, "member:root")],
        );
        assert_eq!(
            without.status, 200,
            "GET {target} without the secret: {}",
            without.body
        );
        assert_eq!(
            without.status, with.status,
            "GET {target}: {} {}",
            without.body, with.body
        );
        assert_eq!(keys(&without.json()), keys(&with.json()), "GET {target}");
        assert!(
            without.json().get(shape).is_some(),
            "GET {target}: {}",
            without.body
        );
        assert_eq!(names(&without), names(&with), "GET {target}");
        assert_eq!(
            without.header("content-type"),
            with.header("content-type"),
            "GET {target}"
        );
        assert!(
            !without.body.contains("member") && !without.body.contains("root"),
            "GET {target} echoes nothing of the request: {}",
            without.body
        );
    }
    for method in ["POST", "PUT", "DELETE", "HEAD", "OPTIONS"] {
        for target in ["/livez", "/readyz", "/__spindle/live", "/__spindle/ready"] {
            let answered = ask(address, method, target, &[]);
            assert_eq!(answered.status, 405, "{method} {target}: {}", answered.body);
            assert_eq!(answered.header("allow"), Some("GET"), "{method} {target}");
        }
    }
}

/// On a recording surface that requires the secret, no probe asked without it, under any
/// spelling, and no refused spelling next to one, moves the totals or the records of
/// `/__spindle/requests`; a model path asked with the secret does, so the log counts.
#[test]
fn a_probe_without_the_secret_is_neither_recorded_nor_counted() {
    let listener = Listener::bind(0, exposed()).expect("the listener binds");
    let address = listener.local_addr();
    let log = || {
        let answered = ask(
            address,
            "GET",
            "/__spindle/requests",
            &[(Surface::SECRET_HEADER, SECRET)],
        );
        assert_eq!(answered.status, 200, "{}", answered.body);
        answered.json()
    };
    let before = log();
    for target in [
        "/livez",
        "/readyz",
        "/__spindle/live",
        "/__spindle/ready",
        "/%6Civez",
        "/livez?x=1",
        "/livez/",
        "/LIVEZ",
        "/livez/x",
    ] {
        ask(address, "GET", target, &[]);
        ask(address, "POST", target, &[]);
    }
    let after = log();
    assert_eq!(after["totals"], before["totals"], "{before} {after}");
    assert_eq!(after["recorded"], before["recorded"], "{before} {after}");
    let routed = ask(
        address,
        "GET",
        "/no/route",
        &[(Surface::SECRET_HEADER, SECRET)],
    );
    assert_eq!(routed.status, 404, "{}", routed.body);
    let counted = log();
    assert_ne!(
        counted["totals"], after["totals"],
        "the log counts: {counted}"
    );
}

/// D3: a templated route at the root no longer takes `livez` or `readyz` as its value, under
/// any spelling the alias is matched in; every other value, `LIVEZ` and `livez2` included, still
/// reaches it.
#[test]
fn a_templated_route_at_the_root_no_longer_takes_an_alias() {
    let ir = spindle_spec::load(&fixtures().join("shelf"))
        .expect("the shelf fixture compiles")
        .ir;
    let text = format!(
        "type: ess-http/1
specification:
  system: library
  version: v1
  source_digest: sha256:{}
routes:
  - view: library.shelf.BookById
    method: get
    path: /{{id}}
    parameters: {{id: param.id}}
",
        ir.source_digest()
    );
    let spec = ess_http::HttpSpec::from_yaml(&text).expect("the binding parses");
    let http = ess_http::compile(&spec, &ir, &ess_gen::http::derived(&ir))
        .unwrap_or_else(|refused| panic!("ESS compiles the binding: {refused}"));
    let binding = ess_gen::http::Binding::new(http)
        .unwrap_or_else(|refused| panic!("the binding is servable: {refused}"));
    let surface = Surface::new(&ir, &["shelf".to_owned()], Some(&binding))
        .unwrap_or_else(|refused| panic!("a templated root route is served: {refused}"));
    for (path, probe) in [
        ("/livez", Reserved::Live),
        ("/readyz", Reserved::Ready),
        ("/%6Civez", Reserved::Live),
        ("/ready%7A", Reserved::Ready),
    ] {
        match surface.resolve("GET", path) {
            Resolved::Reserved(reserved) => assert_eq!(reserved, probe, "{path}"),
            _ => panic!("{path} reaches the templated route, not the probe"),
        }
    }
    for path in ["/LIVEZ", "/livez2", "/xlivez", "/readyz%20"] {
        assert!(
            matches!(surface.resolve("GET", path), Resolved::Found(..)),
            "{path} reaches the templated route"
        );
    }
}
