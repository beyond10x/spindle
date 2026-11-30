//! Adversary pass on wave 48 U1, `story:run-component-answers-external-causes`: `run --component`
//! attacked where the unit's own cases (`split_causes.rs`) do not look: a cause reached through a
//! link rather than through the component's own ingress, a call that answers more slowly than a
//! peer's settle bound (D5), and a call that never answers.
//!
//! `tests/fixtures/adversary-w48-u1-relay`: `front` (reached over the network) takes
//! `relay.front.Kick`, whose event a binding relays to `probe` (reached only by that binding) as
//! `relay.approval.Ask`, whose outcome `approved` is an external cause the environment binds to an
//! `[http.approval-desk]` call. Every child is held by a [`Guard`] that kills it when dropped,
//! every wait has a bound below the runner's kill, and every desk listens on `127.0.0.1`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a process may take to listen, to link, to answer or to end.
const START_WITHIN: Duration = Duration::from_secs(10);
/// How long the slow desk holds its first answer: past a peer's 10 s settle bound
/// (`SETTLE_WITHIN`, `crates/spindle-host/src/host/component.rs`), below the call's `timeout_ms`.
const SLOW: Duration = Duration::from_secs(12);
const _: () = assert!(
    SLOW.as_secs() + 3 * START_WITHIN.as_secs() < KILL.as_secs(),
    "the slow case waits on the slow desk and at most three start bounds, below the kill"
);

pub(super) const RELAY: &str = "crates/spindle-cli/tests/fixtures/adversary-w48-u1-relay";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const CAPABILITY: &str = "external.relay.approval.Ask.approved";
pub(super) const TOKEN: &str = "adversary-w48-u1-token";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// A stub approval desk on `127.0.0.1:0`: each request's body is recorded, and it is answered
/// `200 {"holds": true}`, the first one after `first_after`; with `silent`, never.
pub(super) struct Desk {
    address: SocketAddr,
    received: Arc<Mutex<Vec<Value>>>,
}

impl Desk {
    pub(super) fn start(first_after: Duration, silent: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the desk binds");
        let address = listener.local_addr().expect("the desk has an address");
        let received = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&received);
        let count = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let recorded = Arc::clone(&recorded);
                let first = count.fetch_add(1, Ordering::SeqCst) == 0;
                std::thread::spawn(move || {
                    answer(stream, &recorded, first.then_some(first_after), silent);
                });
            }
        });
        Self { address, received }
    }

    pub(super) fn url(&self) -> String {
        format!("http://{}/decide", self.address)
    }

    pub(super) fn received(&self) -> Vec<Value> {
        self.received.lock().expect("the desk's record").clone()
    }
}

/// Reads one request from `stream`, records its body, waits `delay` and answers `200`
/// `{"holds": true}`; with `silent`, holds the connection open unanswered until the case ends.
fn answer(stream: TcpStream, recorded: &Mutex<Vec<Value>>, delay: Option<Duration>, silent: bool) {
    let _ = stream.set_read_timeout(Some(START_WITHIN));
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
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
        if let Some((name, value)) = header.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    recorded
        .lock()
        .expect("the desk's record")
        .push(serde_json::from_slice(&body).unwrap_or(Value::Null));
    if silent {
        std::thread::sleep(KILL);
        return;
    }
    if let Some(delay) = delay {
        std::thread::sleep(delay);
    }
    let reply = json!({"holds": true}).to_string();
    let _ = write!(
        reader.into_inner(),
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{reply}",
        reply.len()
    );
}

/// `relay.front.Kick` with `kick_id` sent to `address` (`Host` its own address, the token where
/// given): the status and the JSON body, or 0 and `null` where no answer came within `within`.
pub(super) fn kick(
    address: SocketAddr,
    token: Option<&str>,
    kick_id: &str,
    within: Duration,
) -> (u16, Value) {
    let ir = spindle_spec::load(&root().join(RELAY))
        .expect("the fixture compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &["front".to_owned()], None)
        .expect("front's surface is routed");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "relay.front.Kick")
        .expect("a route for Kick");
    let input = json!({"kick_id": kick_id});
    let path = route
        .variables()
        .iter()
        .fold(route.path.clone(), |path, variable| {
            let value = match &input[variable.field.as_str()] {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            path.replace(&format!("{{{}}}", variable.field), &value)
        });
    let method = route.method.as_str().to_uppercase();
    let mut stream =
        TcpStream::connect_timeout(&address, START_WITHIN).expect("the ingress takes a connection");
    let body = input.to_string();
    let authorization = token
        .map(|token| format!("Authorization: Bearer {token}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\n{authorization}Connection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    stream.set_read_timeout(Some(within)).expect("a timeout");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    (status, serde_json::from_str(body).unwrap_or(Value::Null))
}

/// A running `b10x-spindle`, killed and reaped when dropped; its stdout lines arrive on `lines`,
/// its stdout and stderr are collected by threads.
pub(super) struct Guard {
    child: Child,
    lines: mpsc::Receiver<String>,
    stdout: Arc<Mutex<String>>,
    stderr: Arc<Mutex<String>>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Guard {
    /// The next stdout line, which must come within `within`.
    pub(super) fn line(&self, within: Duration) -> Value {
        let line = self.lines.recv_timeout(within).unwrap_or_else(|error| {
            panic!(
                "no line within {within:?} ({error}); stdout:\n{}\nstderr:\n{}",
                self.out(),
                self.err()
            )
        });
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?}: {error}"))
    }

    /// Stdout lines until one whose `ran` is `command`, within `within`; that line.
    pub(super) fn ran(&self, command: &str, within: Duration) -> Value {
        let deadline = Instant::now() + within;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self.line(left);
            if line["ran"] == command {
                return line;
            }
        }
    }

    pub(super) fn err(&self) -> String {
        self.stderr
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    pub(super) fn out(&self) -> String {
        self.stdout
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    /// The exit code where the process has ended, `None` while it runs.
    pub(super) fn exited(&mut self) -> Option<Option<i32>> {
        self.child
            .try_wait()
            .expect("observable")
            .map(|status| status.code())
    }
}

/// `b10x-spindle <arguments>` from the workspace root, every `SPINDLE_` variable of this process
/// removed and `variables` set.
fn spindle(arguments: &[&str], variables: &[(&str, String)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command.current_dir(root()).args(arguments);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("SPINDLE_") {
            command.env_remove(name);
        }
    }
    for (name, value) in variables {
        command.env(name, value);
    }
    command
}

fn start(mut command: Command) -> Guard {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("b10x-spindle starts");
    let stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let (sender, lines) = mpsc::channel();
    let out = Arc::new(Mutex::new(String::new()));
    let err = Arc::new(Mutex::new(String::new()));
    let kept = Arc::clone(&out);
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { return };
            if let Ok(mut text) = kept.lock() {
                text.push_str(&line);
                text.push('\n');
            }
            let _ = sender.send(line);
        }
    });
    let kept = Arc::clone(&err);
    std::thread::spawn(move || {
        let mut buffer = [0_u8; 4096];
        while let Ok(read) = stderr.read(&mut buffer) {
            if read == 0 {
                return;
            }
            if let Ok(mut text) = kept.lock() {
                text.push_str(&String::from_utf8_lossy(&buffer[..read]));
            }
        }
    });
    Guard {
        child,
        lines,
        stdout: out,
        stderr: err,
    }
}

/// A port on `127.0.0.1` nobody listens on now.
fn free_port() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    listener.local_addr().expect("bound")
}

/// `laptop-processes.toml` with `channel` bound to `channel` and `probe`'s cause bound to the
/// call at `url` with `timeout_ms`, written to `name` in `directory`; its path.
pub(super) fn document(
    directory: &tempfile::TempDir,
    name: &str,
    channel: &str,
    url: &str,
    timeout_ms: u64,
) -> String {
    let base = std::fs::read_to_string(root().join(PROCESSES)).expect("the environment");
    let mut text = base
        .lines()
        .filter(|line| !line.starts_with("\"external.*\""))
        .map(|line| {
            if line.starts_with("channel = ") {
                format!("channel = [\"{channel}\"]")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    text.push_str(&format!(
        "\n\"{CAPABILITY}\" = [\"approval-desk\"]\n\"external.*\" = [\"operator-prompt\"]\n\n\
         [http.approval-desk]\nmethod = \"POST\"\nurl = \"{url}\"\ntimeout_ms = {timeout_ms}\n"
    ));
    let path = directory.path().join(name);
    std::fs::write(&path, text).expect("the environment is written");
    path.to_str().expect("UTF-8").to_owned()
}

/// The split pair on `environment`: `probe` listening at a port of its own, and `front` linked
/// to it, serving its ingress at the address returned; both have printed their `listening` line.
fn split_pair(environment: &str) -> (Guard, Guard, SocketAddr) {
    split_pair_with(environment, &[])
}

/// [`split_pair`], `front` started with `settings` (`SPINDLE_SETTING_<NAME>`, value) besides its
/// own.
pub(super) fn split_pair_with(
    environment: &str,
    settings: &[(&str, &str)],
) -> (Guard, Guard, SocketAddr) {
    let probe_address = free_port();
    let ingress = free_port();
    let probe = start(spindle(
        &["run", RELAY, "--environment", environment],
        &[
            ("SPINDLE_COMPONENT", "probe".to_owned()),
            ("SPINDLE_LISTEN", probe_address.to_string()),
        ],
    ));
    let line = probe.line(START_WITHIN);
    assert!(
        line.get("listening").is_some(),
        "probe listens: {line}; stderr:\n{}",
        probe.err()
    );
    let mut variables = vec![
        ("SPINDLE_COMPONENT", "front".to_owned()),
        ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
        ("SPINDLE_PEER_PROBE", probe_address.to_string()),
        ("SPINDLE_SETTING_INGRESS", ingress.to_string()),
        ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
    ];
    variables.extend(
        settings
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned())),
    );
    let front = start(spindle(
        &["run", RELAY, "--environment", environment],
        &variables,
    ));
    let line = front.line(START_WITHIN);
    assert!(
        line.get("listening").is_some(),
        "front listens: {line}; stderr:\n{}",
        front.err()
    );
    (front, probe, ingress)
}

/// D1, on a cause reached through a link: `front`'s `Kick`, relayed to `probe` by a binding,
/// makes `probe` ask its desk once for `relay.approval.Ask.approved` and run `Ask` `approved`;
/// `front` answers the same status the served run answers to the same request.
#[test]
fn a_cause_reached_through_a_link_is_asked_of_its_call() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let served_desk = Desk::start(Duration::ZERO, false);
    let served_environment = document(&dir, "served.toml", "in-process", &served_desk.url(), 1000);
    let served = start(spindle(
        &[
            "run",
            RELAY,
            "--environment",
            &served_environment,
            "--port",
            "0",
        ],
        &[],
    ));
    let line = served.line(START_WITHIN);
    let served_address: SocketAddr = line["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("the served run listens: {line}; {}", served.err()));
    let (served_status, served_body) = kick(served_address, None, "k1", START_WITHIN);
    assert_eq!(
        served_desk.received().len(),
        1,
        "the served run asks its desk: {served_status} {served_body}"
    );

    let desk = Desk::start(Duration::ZERO, false);
    let environment = document(&dir, "split.toml", "tcp", &desk.url(), 1000);
    let (front, probe, ingress) = split_pair(&environment);
    let (status, body) = kick(ingress, Some(TOKEN), "k1", START_WITHIN);
    assert_eq!(
        (status, &body["outcome"]),
        (served_status, &served_body["outcome"]),
        "front answers as the served run: {body}; front:\n{}\nprobe:\n{}",
        front.err(),
        probe.err()
    );
    let ran = probe.ran("relay.approval.Ask", START_WITHIN);
    assert_eq!(
        (&ran["cause"], &ran["outcome"]),
        (&json!("delivered"), &json!("approved")),
        "{ran}"
    );
    let received = desk.received();
    assert_eq!(received.len(), 1, "exactly one request: {received:?}");
    assert_eq!(received[0]["capability"], CAPABILITY, "{received:?}");
}

/// `front`'s settle bound in [`a_call_slower_than_a_peers_settle_fails_only_that_request`], the
/// setting `settle_within` in seconds, where the product default is 10 s
/// (`story:test-step-headroom`, D2).
const SETTLE: Duration = Duration::from_secs(1);
/// How long the slow desk holds its first answer there: past [`SETTLE`], below the call's
/// `timeout_ms`.
const SLOW_CALL: Duration = Duration::from_millis(1500);

/// D5, as the `run` help words it: "a peer waits at most 10 s for what its command led to here:
/// a peer that waits longer fails its request". `front` runs with the setting `settle_within`
/// at [`SETTLE`], and the desk holds its first answer [`SLOW_CALL`], past it (`timeout_ms`
/// 20000): `front`'s first `Kick` is answered `501` after about [`SETTLE`], while `probe` runs
/// `Ask` `approved` once the desk answers. Failing one request is all it does: both processes
/// still run, and a second `Kick`, the desk now prompt, is answered `2xx`.
#[test]
fn a_call_slower_than_a_peers_settle_fails_only_that_request() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Desk::start(SLOW_CALL, false);
    let environment = document(&dir, "split.toml", "tcp", &desk.url(), 20_000);
    let settle = SETTLE.as_secs().to_string();
    let (mut front, mut probe, ingress) =
        split_pair_with(&environment, &[("SPINDLE_SETTING_SETTLE_WITHIN", &settle)]);
    let asked = Instant::now();
    let (status, body) = kick(ingress, Some(TOKEN), "k1", SLOW_CALL + START_WITHIN);
    let waited = asked.elapsed();
    assert_eq!(
        status,
        501,
        "front fails the request it waited on past {SETTLE:?} ({waited:?}): {body}; front:\n{}",
        front.err()
    );
    let ran = probe.ran("relay.approval.Ask", SLOW_CALL + START_WITHIN);
    assert_eq!(ran["outcome"], "approved", "{ran}; probe:\n{}", probe.err());
    // Let a late settlement reach front before asking again.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        (front.exited(), probe.exited()),
        (None, None),
        "both still run; front:\n{}\nprobe:\n{}",
        front.err(),
        probe.err()
    );
    let (status, body) = kick(ingress, Some(TOKEN), "k2", START_WITHIN);
    assert!(
        (200..300).contains(&status),
        "the second Kick is answered: {status} {body}; front:\n{}\nprobe:\n{}",
        front.err(),
        probe.err()
    );
    assert_eq!(desk.received().len(), 2, "{:?}", desk.received());
}

/// A call whose desk never answers fails at its `timeout_ms` (1000): `probe` does not run `Ask`
/// `approved`, keeps running, and `front`'s `Kick` is answered within the settle bound.
#[test]
fn a_call_that_never_answers_times_out_and_the_pair_runs_on() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Desk::start(Duration::ZERO, true);
    let environment = document(&dir, "split.toml", "tcp", &desk.url(), 1000);
    let (mut front, mut probe, ingress) = split_pair(&environment);
    let (status, body) = kick(ingress, Some(TOKEN), "k1", START_WITHIN);
    assert!(
        status != 0,
        "front answers within {START_WITHIN:?}: {body}; front:\n{}",
        front.err()
    );
    assert!(
        !probe.out().contains("\"approved\""),
        "no approval without an answer: {}",
        probe.out()
    );
    assert_eq!(
        (front.exited(), probe.exited()),
        (None, None),
        "both still run; front:\n{}\nprobe:\n{}",
        front.err(),
        probe.err()
    );
    assert_eq!(desk.received().len(), 1, "{:?}", desk.received());
}

/// How long the process launcher gives an instance between `SIGTERM` and `SIGKILL`
/// (`ProcessLauncher::new`, `crates/spindle-target/src/process.rs`), which `deploy`'s control
/// process launches every instance with (`crates/spindle-control/src/control.rs`).
const LAUNCHER_GRACE: Duration = Duration::from_secs(5);

/// The `run` help: "SIGINT or SIGTERM exits 130 or 143", and "Its state is kept in a temporary
/// directory removed when it ends". `probe`, blocked in a call its desk holds 12 s
/// (`timeout_ms` 20000) for a cause `front`'s `Kick` led to, is sent SIGTERM: it exits 143 within
/// the launcher's grace, before the launcher's SIGKILL would leave its state directory behind,
/// and that directory is gone.
#[test]
fn sigterm_during_a_call_exits_within_the_launchers_grace() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let desk = Desk::start(SLOW, false);
    let environment = document(&dir, "split.toml", "tcp", &desk.url(), 20_000);
    let probe_address = free_port();
    let ingress = free_port();
    let mut command = spindle(
        &["run", RELAY, "--environment", &environment],
        &[
            ("SPINDLE_COMPONENT", "probe".to_owned()),
            ("SPINDLE_LISTEN", probe_address.to_string()),
        ],
    );
    command.env("TMPDIR", state.path());
    let mut probe = start(command);
    let line = probe.line(START_WITHIN);
    assert!(line.get("listening").is_some(), "probe listens: {line}");
    let front = start(spindle(
        &["run", RELAY, "--environment", &environment],
        &[
            ("SPINDLE_COMPONENT", "front".to_owned()),
            ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
            ("SPINDLE_PEER_PROBE", probe_address.to_string()),
            ("SPINDLE_SETTING_INGRESS", ingress.to_string()),
            ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
        ],
    ));
    let line = front.line(START_WITHIN);
    assert!(line.get("listening").is_some(), "front listens: {line}");
    std::thread::spawn(move || kick(ingress, Some(TOKEN), "k1", SLOW + START_WITHIN));
    let deadline = Instant::now() + START_WITHIN;
    while desk.received().is_empty() {
        assert!(
            Instant::now() < deadline,
            "the desk was asked; probe:\n{}",
            probe.err()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let pid = rustix::process::Pid::from_raw(i32::try_from(probe.child.id()).expect("a pid"))
        .expect("a pid above 0");
    rustix::process::kill_process(pid, rustix::process::Signal::TERM).expect("SIGTERM is sent");
    let signalled = Instant::now();
    let code = loop {
        if let Some(code) = probe.exited() {
            break code;
        }
        if signalled.elapsed() >= LAUNCHER_GRACE {
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let took = signalled.elapsed();
    assert_eq!(
        code,
        Some(143),
        "probe exits 143 within the launcher's {LAUNCHER_GRACE:?} grace once SIGTERM arrives in \
         a call (waited {took:?}); stderr:\n{}",
        probe.err()
    );
    let left = std::fs::read_dir(state.path())
        .expect("the state directory's parent")
        .count();
    assert_eq!(left, 0, "the state directory is removed");
    drop(front);
}
