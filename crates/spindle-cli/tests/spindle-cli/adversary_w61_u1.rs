//! Adversary cases of wave 61, unit 1 (`story:otlp-trace-export`): a served `run --observe
//! --observe-traces` exporting each trace over OTLP/HTTP with JSON to the `[http.<name>]` call
//! `[observe] otlp_traces` names.
//!
//! Each case starts one `b10x-spindle run` of `examples/rally` with a receiver of its own on
//! 127.0.0.1, its port bound and held while the case runs, and ends within one deadline. A case
//! drives traffic with unrouted `GET` requests where the trace's content does not matter: each is
//! recorded and traced (an ingress span alone), so each is exported (D8).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::Value;

use super::observe::{root, samples, text};

const RALLY: &str = "examples/rally/ess";
const FAMILY: &str = "spindle_trace_exports_total";
/// The one deadline of a case.
const CASE: Duration = Duration::from_secs(20);
const READ: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(10);

/// One request a receiver read: when, its line, its headers, its body, the status it answered.
#[derive(Debug, Clone)]
struct Got {
    at: Instant,
    line: String,
    headers: Vec<(String, String)>,
    body: Value,
    status: Option<u16>,
}

/// A plain-HTTP collector stand-in: answers the status it holds, after `delay_ms`, or never.
struct Receiver {
    address: SocketAddr,
    status: Arc<AtomicU16>,
    delay_ms: Arc<AtomicU64>,
    silent: Arc<AtomicBool>,
    got: Arc<Mutex<Vec<Got>>>,
}

impl Receiver {
    fn start(status: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the receiver binds");
        let address = listener.local_addr().expect("an address");
        let receiver = Self {
            address,
            status: Arc::new(AtomicU16::new(status)),
            delay_ms: Arc::new(AtomicU64::new(0)),
            silent: Arc::new(AtomicBool::new(false)),
            got: Arc::new(Mutex::new(Vec::new())),
        };
        let (status, delay, silent, got) = (
            Arc::clone(&receiver.status),
            Arc::clone(&receiver.delay_ms),
            Arc::clone(&receiver.silent),
            Arc::clone(&receiver.got),
        );
        let held: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let (status, delay, silent, got, held) = (
                    Arc::clone(&status),
                    Arc::clone(&delay),
                    Arc::clone(&silent),
                    Arc::clone(&got),
                    Arc::clone(&held),
                );
                std::thread::spawn(move || {
                    let Some(((line, headers, body), mut stream)) = read_request(stream) else {
                        return;
                    };
                    let at = Instant::now();
                    let quiet = silent.load(Ordering::SeqCst);
                    let answered = status.load(Ordering::SeqCst);
                    got.lock().expect("the record").push(Got {
                        at,
                        line,
                        headers,
                        body,
                        status: (!quiet).then_some(answered),
                    });
                    if quiet {
                        held.lock().expect("held").push(stream);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(delay.load(Ordering::SeqCst)));
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {answered} Answer\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                });
            }
        });
        receiver
    }

    fn url(&self) -> String {
        format!("http://{}/v1/traces", self.address)
    }

    fn got(&self) -> Vec<Got> {
        self.got.lock().expect("the record").clone()
    }
}

/// A request line, its headers (lower-case names) and its JSON body.
type Request = (String, Vec<(String, String)>, Value);

/// Reads one HTTP/1.1 request, and hands back the stream to answer on.
fn read_request<S: Read>(stream: S) -> Option<(Request, S)> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return None;
    }
    let mut headers = Vec::new();
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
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
    reader.read_exact(&mut body).ok()?;
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    Some((
        (line.trim_end().to_owned(), headers, body),
        reader.into_inner(),
    ))
}

/// The environment: laptop's `[provides]`, `[observe] otlp_traces = "otlp"` and `[http.otlp]`
/// with `call` as its body.
fn environment(directory: &Path, call: &str) -> std::path::PathBuf {
    let text = format!(
        "format = \"spindle-environment/1\"\nname = \"otlp\"\nos = \"linux\"\narch = \"x86_64\"\n\n\
         [provides]\n\"store.durable\" = [\"sqlite\", \"memory\"]\n\"store.ephemeral\" = [\"memory\"]\n\
         \"identity.mint\" = [\"uuid-v4\"]\nclock = [\"system\"]\ntimer = [\"tokio\"]\n\
         channel = [\"in-process\"]\nprojection = [\"in-process\"]\n\
         \"ingress.network\" = [\"http-loopback\"]\n\"ingress.command_line\" = [\"terminal\"]\n\
         \"external.*\" = [\"operator-prompt\"]\n\n\
         [observe]\notlp_traces = \"otlp\"\n\n[http.otlp]\n{call}"
    );
    let path = directory.join("otlp.toml");
    std::fs::write(&path, text).expect("the environment is written");
    path
}

/// A running `b10x-spindle run`, its stderr read line by line; killed when dropped.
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
    /// `run` of rally with `--observe --observe-traces`, the `[http.otlp]` body `call`, the
    /// variables `variables`; `Err` with its stderr where it did not listen before `deadline`.
    fn start(
        deadline: Instant,
        call: &str,
        variables: &[(&str, &str)],
        arguments: &[&str],
    ) -> Result<Self, String> {
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
        let environment = environment(directory.path(), call);
        let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
        command
            .current_dir(root())
            .args(["run", RALLY, "--environment"])
            .arg(&environment)
            .arg("--state")
            .arg(directory.path().join("state"))
            .args(["--observe", "--observe-traces"])
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (variable, value) in variables {
            command.env(variable, value);
        }
        let mut child = command.spawn().expect("b10x-spindle starts");
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let lines = child.stderr.take().expect("stderr");
        let written = Arc::clone(&stderr);
        std::thread::spawn(move || {
            for line in BufReader::new(lines).lines() {
                let Ok(line) = line else { return };
                written.lock().expect("stderr").push(line);
            }
        });
        let stdout = child.stdout.take().expect("stdout");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(stdout).read_line(&mut line);
            let _ = sender.send(line);
        });
        let line = receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_default();
        let address = serde_json::from_str::<Value>(&line)
            .ok()
            .and_then(|ready| ready["listening"].as_str().and_then(|a| a.parse().ok()));
        let Some(address) = address else {
            let _ = child.kill();
            let _ = child.wait();
            std::thread::sleep(Duration::from_millis(100));
            return Err(stderr.lock().expect("stderr").join("\n"));
        };
        Ok(Self {
            child,
            address,
            stderr,
            _directory: directory,
        })
    }

    fn stderr(&self) -> Vec<String> {
        self.stderr.lock().expect("stderr").clone()
    }

    /// One unrouted `GET`: its status.
    fn poke(&self) -> u16 {
        poke(self.address)
    }

    /// Every series of the family, by `exported`.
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

    fn metrics_text(&self) -> String {
        text(self.address, "GET", "/__spindle/metrics").2
    }
}

/// One unrouted `GET` on its own connection: the status answered.
fn poke(address: SocketAddr) -> u16 {
    let mut stream = TcpStream::connect_timeout(&address, READ).expect("the listener accepts");
    stream.set_read_timeout(Some(READ)).expect("a timeout");
    write!(
        stream,
        "GET /adversary-w61-unrouted HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .expect("written");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    answer
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {answer:?}"))
}

fn until<T>(deadline: Instant, what: &str, mut probe: impl FnMut() -> Option<T>) -> T {
    loop {
        if let Some(found) = probe() {
            return found;
        }
        assert!(
            Instant::now() < deadline,
            "{what} before the case's deadline"
        );
        std::thread::sleep(POLL);
    }
}

fn count(exports: &BTreeMap<String, f64>, exported: &str) -> u64 {
    // The counts are small integers.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    exports.get(exported).map_or(0, |value| *value as u64)
}

/// The distinct trace ids of a received body.
fn trace_ids(body: &Value) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for resource in body["resourceSpans"].as_array().into_iter().flatten() {
        for scope in resource["scopeSpans"].as_array().into_iter().flatten() {
            for span in scope["spans"].as_array().into_iter().flatten() {
                if let Some(id) = span["traceId"].as_str() {
                    ids.insert(id.to_owned());
                }
            }
        }
    }
    ids
}

/// The lines saying the export fails.
fn failing(stderr: &[String]) -> Vec<String> {
    stderr
        .iter()
        .filter(|line| line.contains("trace export failing"))
        .cloned()
        .collect()
}

/// A plain call to `url` within `timeout_ms`, with `extra` lines.
fn call(method: &str, url: &str, timeout_ms: u64, extra: &str) -> String {
    format!("method = \"{method}\"\nurl = \"{url}\"\ntimeout_ms = {timeout_ms}\n{extra}")
}

/// D2 refuses a call whose method is not `POST` and accepts `post` written in any case
/// (`eq_ignore_ascii_case`); `Call::new` then sends the bytes as written, and HTTP methods are
/// case-sensitive (RFC 9110 § 9.1), so a collector gets `post /v1/traces`, which it does not
/// know. Either the document is refused or the collector gets `POST`.
#[test]
fn a_lowercase_post_reaches_the_collector_as_post() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200);
    let run = match Run::start(deadline, &call("post", &receiver.url(), 2000, ""), &[], &[]) {
        Ok(run) => run,
        Err(stderr) => {
            assert!(stderr.contains("POST"), "refused naming POST: {stderr}");
            return;
        }
    };
    assert_eq!(run.poke(), 404);
    let got = until(deadline, "a post", || {
        Some(receiver.got()).filter(|got| !got.is_empty())
    });
    assert!(
        got[0].line.starts_with("POST "),
        "the request line a collector reads: {:?}",
        got[0].line
    );
}

/// A test CA and a certificate it issued for the address 127.0.0.1 alone.
struct Authority {
    ca: String,
    certificate: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
}

impl Authority {
    fn generate() -> Self {
        let ca_key = rcgen::KeyPair::generate().expect("a CA key");
        let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).expect("CA parameters");
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::CrlSign,
        ];
        ca.distinguished_name
            .push(rcgen::DnType::CommonName, "spindle adversary CA");
        let ca = rcgen::CertifiedIssuer::self_signed(ca, ca_key).expect("the CA signs itself");
        let key = rcgen::KeyPair::generate().expect("a server key");
        let mut server =
            rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()]).expect("parameters");
        server.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
        let certificate = server.signed_by(&key, &*ca).expect("issued");
        Self {
            ca: ca.pem(),
            certificate: certificate.der().clone(),
            key: PrivatePkcs8KeyDer::from(key.serialize_der()),
        }
    }
}

/// A TLS server on 127.0.0.1 presenting `authority`'s certificate; the number of handshakes it
/// was asked for.
fn tls_receiver(authority: &Authority) -> (SocketAddr, Arc<AtomicU64>) {
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("protocol versions")
    .with_no_client_auth()
    .with_single_cert(
        vec![authority.certificate.clone()],
        PrivateKeyDer::Pkcs8(authority.key.clone_key()),
    )
    .expect("the certificate and key");
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").expect("the receiver binds");
    let address = listener.local_addr().expect("an address");
    let asked = Arc::new(AtomicU64::new(0));
    let counted = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            counted.fetch_add(1, Ordering::SeqCst);
            let config = Arc::clone(&config);
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(READ));
                let Ok(connection) = rustls::ServerConnection::new(config) else {
                    return;
                };
                let mut tls = rustls::StreamOwned::new(connection, stream);
                let mut buffer = [0; 1024];
                let _ = tls.read(&mut buffer);
            });
        }
    });
    (address, asked)
}

/// D6 names the call by its table, never where it points, and the implementation removes the
/// address of a refused connection from the line. A certificate that does not name the host the
/// call's URL names fails the post; the line saying so names that host.
#[test]
fn a_certificate_failure_line_names_no_host() {
    let deadline = Instant::now() + CASE;
    let authority = Authority::generate();
    let (address, asked) = tls_receiver(&authority);
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ca = directory.path().join("ca.pem");
    std::fs::write(&ca, &authority.ca).expect("the CA is written");
    let url = format!("https://localhost:{}/v1/traces", address.port());
    let run = Run::start(
        deadline,
        &call(
            "POST",
            &url,
            2000,
            &format!("ca_file = \"{}\"\n", ca.display()),
        ),
        &[],
        &[],
    )
    .unwrap_or_else(|stderr| panic!("the run listens: {stderr}"));
    assert_eq!(run.poke(), 404);
    until(deadline, "failed 1", || {
        (count(&run.exports(), "failed") == 1).then_some(())
    });
    assert!(asked.load(Ordering::SeqCst) >= 1, "the receiver was asked");
    let lines = until(deadline, "a failing line", || {
        Some(failing(&run.stderr())).filter(|lines| !lines.is_empty())
    });
    for line in &lines {
        assert!(
            !line.contains("localhost") && !line.contains("127.0.0.1"),
            "the failing line names a host: {line}"
        );
    }
}

/// D5 and D6: a burst while the collector is slow leaves in batches of at most 64; every trace
/// recorded is sent exactly once, and `sent` equals the traces recorded, no `failed`, no
/// `dropped` (the queue is the ring's 256).
#[test]
fn a_burst_is_sent_once_in_batches_of_at_most_64() {
    const BURST: usize = 150;
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200);
    receiver.delay_ms.store(300, Ordering::SeqCst);
    let run = Run::start(deadline, &call("POST", &receiver.url(), 2000, ""), &[], &[])
        .unwrap_or_else(|stderr| panic!("the run listens: {stderr}"));
    for _ in 0..BURST {
        assert_eq!(run.poke(), 404);
    }
    let exports = until(deadline, "sent 150", || {
        Some(run.exports()).filter(|exports| count(exports, "sent") >= BURST as u64)
    });
    assert_eq!(count(&exports, "sent"), BURST as u64, "{exports:?}");
    assert_eq!(exports.len(), 1, "no failed or dropped: {exports:?}");
    let got = receiver.got();
    let mut seen = BTreeSet::new();
    let mut total = 0;
    for one in &got {
        let ids = trace_ids(&one.body);
        assert!(!ids.is_empty(), "no empty post: {:?}", one.body);
        assert!(ids.len() <= 64, "a batch of {} traces", ids.len());
        total += ids.len();
        seen.extend(ids);
    }
    assert_eq!(total, BURST, "each trace sent once: {} posts", got.len());
    assert_eq!(seen.len(), BURST);
    assert!(
        got.iter().any(|one| trace_ids(&one.body).len() > 1),
        "batches form while a post is under way: {} posts",
        got.len()
    );
}

/// D5: a failing call's pause doubles from 100 ms, a success resets it to 100 ms; D6: the
/// secret reaches no stderr line, no metric and no exported body; and every trace recorded is
/// counted `sent`, `failed` or `dropped` once the queue is drained.
#[test]
fn the_pause_doubles_and_a_success_resets_it() {
    const SECRET: &str = "adversary-w61-otlp-secret";
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(503);
    let run = Run::start(
        deadline,
        &call(
            "POST",
            &receiver.url(),
            2000,
            "backoff_cap_ms = 5000\nsecret_env = \"SPINDLE_ADV_W61_TOKEN\"\n",
        ),
        &[("SPINDLE_ADV_W61_TOKEN", SECRET)],
        &[],
    )
    .unwrap_or_else(|stderr| panic!("the run listens: {stderr}"));
    // Traffic every 10 ms, so a trace is queued whenever a pause ends.
    let stop = Arc::new(AtomicBool::new(false));
    let sent = Arc::new(AtomicU64::new(0));
    let pump = {
        let (stop, sent, address) = (Arc::clone(&stop), Arc::clone(&sent), run.address);
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                assert_eq!(poke(address), 404);
                sent.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    };
    // Four failing posts: pauses of 100, 200 and 400 ms between them.
    let failed = until(deadline, "four failing posts", || {
        Some(receiver.got()).filter(|got| got.len() >= 4)
    });
    receiver.status.store(200, Ordering::SeqCst);
    let gaps: Vec<Duration> = failed[..4]
        .windows(2)
        .map(|pair| pair[1].at.duration_since(pair[0].at))
        .collect();
    assert!(
        gaps[1] >= Duration::from_millis(180) && gaps[2] >= Duration::from_millis(360),
        "the pause doubles: gaps {gaps:?}"
    );
    // The next post, after a pause of 800 ms, succeeds.
    until(deadline, "a post answered 200", || {
        receiver
            .got()
            .iter()
            .any(|got| got.status == Some(200))
            .then_some(())
    });
    receiver.status.store(503, Ordering::SeqCst);
    // The first post failing after the success, and the one after it: 100 ms apart where the
    // success reset the pause, 1600 ms where it did not.
    let (first, next) = until(deadline, "two failing posts after the success", || {
        let got = receiver.got();
        let success = got.iter().rposition(|got| got.status == Some(200))?;
        let after: Vec<&Got> = got[success + 1..]
            .iter()
            .filter(|got| got.status == Some(503))
            .collect();
        (after.len() >= 2).then(|| (after[0].at, after[1].at))
    });
    let gap = next.duration_since(first);
    assert!(
        gap < Duration::from_millis(1000),
        "a success resets the pause to 100 ms: the next failing posts are {gap:?} apart"
    );
    stop.store(true, Ordering::SeqCst);
    pump.join().expect("the traffic thread ends");
    let recorded = sent.load(Ordering::SeqCst);
    let exports = until(deadline, "every trace counted", || {
        let exports = run.exports();
        let counted =
            count(&exports, "sent") + count(&exports, "failed") + count(&exports, "dropped");
        (counted >= recorded).then_some(exports)
    });
    let counted = count(&exports, "sent") + count(&exports, "failed") + count(&exports, "dropped");
    assert_eq!(counted, recorded, "{exports:?}");
    let received: usize = receiver
        .got()
        .iter()
        .map(|got| trace_ids(&got.body).len())
        .sum();
    assert_eq!(
        received as u64,
        count(&exports, "sent") + count(&exports, "failed"),
        "each trace posted is counted once: {exports:?}"
    );
    for got in receiver.got() {
        assert_eq!(
            got.headers
                .iter()
                .find(|(name, _)| name == "authorization")
                .map(|(_, value)| value.as_str()),
            Some("Bearer adversary-w61-otlp-secret")
        );
        assert!(!got.body.to_string().contains(SECRET), "{}", got.body);
    }
    for line in run.stderr() {
        assert!(!line.contains(SECRET), "{line}");
    }
    assert!(!run.metrics_text().contains(SECRET));
}

/// D5: a run told to end while its post waits on a collector that never answers leaves after
/// that post, at most the call's `timeout_ms`, and exits 143 as on any SIGTERM.
#[test]
fn a_signal_ends_a_run_whose_post_is_stalled() {
    let deadline = Instant::now() + CASE;
    let receiver = Receiver::start(200);
    receiver.silent.store(true, Ordering::SeqCst);
    let mut run = Run::start(deadline, &call("POST", &receiver.url(), 1500, ""), &[], &[])
        .unwrap_or_else(|stderr| panic!("the run listens: {stderr}"));
    assert_eq!(run.poke(), 404);
    until(deadline, "a post under way", || {
        (!receiver.got().is_empty()).then_some(())
    });
    let signalled = Instant::now();
    rustix::process::kill_process(
        rustix::process::Pid::from_child(&run.child),
        rustix::process::Signal::TERM,
    )
    .expect("SIGTERM is sent");
    let status = until(deadline, "the run exits", || {
        run.child.try_wait().expect("the run is waited on")
    });
    let took = signalled.elapsed();
    assert_eq!(
        status.code(),
        Some(143),
        "the run ends on its signal: {:?}",
        run.stderr()
    );
    assert!(
        took < Duration::from_millis(4500),
        "the end waits the post's 1500 ms at most, beside the listener's grace: {took:?}"
    );
}
