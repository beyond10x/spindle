//! `story:run-reads-cloudspec-environment`, D3: a surface made `proving_callers` reads the proxy's
//! secret in the header [`Surface::secret_header`] names, `Spindle-Proxy-Secret` where it names
//! none; a name that is no HTTP field name, or that is the caller's header, is refused.
//!
//! The fixture `tests/fixtures/grants` declares one component, `ledger`, whose clerk may note an
//! entry (`POST /notes/{number}`, `tests/fixtures/grants-http.yaml`).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use ess_compiler::EssIr;
use serde_json::{Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{Listener, Surface, SurfaceError};

const COMPONENT: &str = "ledger";
const CLERK: &str = "vault.ledger.Clerk";
const HEADER: &str = "X-Caller";
const SECRET: &str = "proxy-secret-31d7";
const NAMED: &str = "X-Proxy-Token";

const STEPS: usize = 50;
const WAIT: Duration = Duration::from_millis(200);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn ir() -> EssIr {
    spindle_spec::load(&fixtures().join("grants"))
        .unwrap_or_else(|error| panic!("the grants fixture compiles: {error:?}"))
        .ir
}

fn binding(ir: &EssIr) -> ess_gen::http::Binding {
    let text = std::fs::read_to_string(fixtures().join("grants-http.yaml")).expect("the binding");
    let spec = ess_http::HttpSpec::from_yaml(&text).expect("the binding parses");
    let http = ess_http::compile(&spec, ir, &ess_gen::http::derived(ir))
        .unwrap_or_else(|refused| panic!("ESS refuses the binding: {refused}"));
    ess_gen::http::Binding::new(http).unwrap_or_else(|refused| panic!("not servable: {refused}"))
}

fn in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"grants\"\n",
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
        "\"ingress.network\" = [\"http-loopback\"]\n",
    ))
    .expect("the in-memory environment parses")
}

/// The ledger's surface proving callers in [`HEADER`].
fn proving(ir: &EssIr) -> Surface {
    Surface::proving_callers(
        ir,
        &[COMPONENT.to_owned()],
        Some(&binding(ir)),
        HEADER,
        SECRET,
    )
    .unwrap_or_else(|refused| panic!("the ledger surface is served: {refused}"))
}

/// A clerk's note of entry `number`, the secret in `secret_header`.
fn note(number: u32, secret_header: &str) -> String {
    let body = "{\"title\": \"a\"}";
    format!(
        "POST /notes/{number} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
         {HEADER}: {{\"actor\": \"{CLERK}\"}}\r\n{secret_header}: {SECRET}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn a_configured_secret_header_is_admitted_and_the_default_refused() {
    let model = ir();
    let surface = match proving(&model).secret_header(NAMED) {
        Ok(surface) => surface,
        Err(refused) => panic!("{NAMED} is a secret header: {refused}"),
    };
    let listener = Listener::bind(0, surface).expect("the listener binds");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let mut host = Host::new(
        model,
        &in_memory(),
        Arc::new(ManualClock::new()),
        state.path(),
    )
    .unwrap_or_else(|error| panic!("the host admits the ledger: {error}"));
    let (status, body) = served(&listener, &mut host, note(7, NAMED));
    assert_eq!(status, 201, "the secret in {NAMED}: {body}");
    let (status, body) = served(&listener, &mut host, note(8, Surface::SECRET_HEADER));
    assert_eq!(
        (status, &body),
        (403, &json!({"refused": "not granted", "actor": null})),
        "the secret in {} beside a configured header",
        Surface::SECRET_HEADER
    );

    for named in ["X-CALLER", "X Token"] {
        match proving(&ir()).secret_header(named) {
            Ok(_) => panic!("{named:?} is refused as the secret header"),
            Err(SurfaceError::Header {
                header,
                secret_header,
            }) => {
                let header =
                    header.unwrap_or_else(|| panic!("{named:?}: the caller header is held"));
                assert!(header.eq_ignore_ascii_case(HEADER), "{header}");
                assert_eq!(secret_header, named);
                let text = SurfaceError::Header {
                    header: Some(header.clone()),
                    secret_header: secret_header.clone(),
                }
                .to_string();
                assert!(text.contains(&header), "{text}");
                assert!(text.contains(named), "{text}");
            }
            Err(other) => panic!("{named:?}: {other}"),
        }
    }
}

/// A header no proxy forwards as it came (RFC 9110 §7.6.1) or that the listener reads itself to
/// frame or route a request carries neither the proxy's secret nor a caller's proof: each is
/// refused as either header, and the text names it.
#[test]
fn a_header_no_proxy_carries_is_refused_as_either_header() {
    let model = ir();
    for named in [
        "Connection",
        "keep-alive",
        "Proxy-Connection",
        "TE",
        "Trailer",
        "Transfer-Encoding",
        "Upgrade",
        "Proxy-Authenticate",
        "Proxy-Authorization",
        "Content-Length",
        "Content-Type",
        "HOST",
        "Expect",
    ] {
        match proving(&model).secret_header(named) {
            Ok(_) => panic!("{named} is refused as the secret header"),
            Err(refused @ SurfaceError::Header { .. }) => {
                assert!(refused.to_string().contains(named), "{refused}");
            }
            Err(other) => panic!("{named}: {other}"),
        }
        match Surface::proving_callers(&model, &[COMPONENT.to_owned()], None, named, SECRET) {
            Ok(_) => panic!("{named} is refused as the caller's header"),
            Err(refused @ SurfaceError::Header { .. }) => {
                let text = refused.to_string();
                assert!(text.contains(named), "{text}");
                assert!(text.contains("caller"), "{text}");
            }
            Err(other) => panic!("{named}: {other}"),
        }
    }
}

fn served(listener: &Listener, host: &mut Host, text: String) -> (u16, Value) {
    let address = listener.local_addr();
    let client = thread::spawn(move || exchange(address, &text));
    for _ in 0..STEPS {
        if client.is_finished() {
            break;
        }
        if let Some(exchange) = listener.next(WAIT) {
            exchange.serve(host);
        }
    }
    assert!(client.is_finished(), "the request was not answered in time");
    client.join().expect("the client thread")
}

fn exchange(address: SocketAddr, text: &str) -> (u16, Value) {
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .expect("a read timeout");
    stream
        .write_all(text.as_bytes())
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
    let body = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(body).unwrap_or_else(|_| panic!("not JSON: {body}"))
    };
    (status, body)
}
