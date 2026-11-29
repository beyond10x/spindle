//! Adversary pass on wave 45 U2, `story:run-one-component`: `run --component` attacked where the
//! unit's own cases (`run_component.rs`) do not look: the signals and the link bound while
//! linking, the guarded ingress before every link is up, a link that closes in either direction
//! on a specification whose events go one way, the temporary state, the `[seed]` refusal, a
//! specification whose external cause the environment binds to an HTTP call, and the
//! `--link-within` setting read by a `run` without `--component`.
//!
//! Every child is held by a [`Guard`] that kills it when dropped, and every wait has a hard bound
//! below the runner's kill. On Linux the link listeners of a case are on a loopback host of its
//! own (`127.53.245.<n>`, [`host_of`]) at a port it holds on `127.0.0.1`; elsewhere a port is
//! picked and let go. Each ingress port is picked and let go.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a process may take to listen, to link or to answer.
const START_WITHIN: Duration = Duration::from_secs(10);
/// How long a process may take to end once told to, or once its peer went.
const END_WITHIN: Duration = Duration::from_secs(5);
const _: () = assert!(
    2 * (START_WITHIN.as_secs() + 2 * END_WITHIN.as_secs()) < KILL.as_secs(),
    "a_closed_link_ends_both_ends_naming_the_peer links two pairs, each under one start bound and two end bounds, below the kill"
);

const NOTES: &str = "crates/spindle-control/tests/fixtures/notes";
const HTTP_CAUSE: &str = "crates/spindle-cli/tests/fixtures/served-http-cause";
const LAPTOP: &str = "examples/environments/laptop.toml";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const TOKEN: &str = "adversary-w45-u2-token";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// Every case of this file that lets a child bind a link listener, in order: on Linux the
/// `n`-th listens on `127.53.245.<n>`.
const CASES: [&str; 6] = [
    "sigint_while_awaiting_a_link_exits_130",
    "sigterm_while_connecting_exits_143",
    "a_peer_that_never_links_is_named_within_link_within",
    "the_ingress_is_guarded_before_every_link_is_up",
    "a_closed_link_ends_both_ends_naming_the_peer",
    "the_state_directory_is_removed_on_sigterm",
];

fn host_of(case: &str) -> Ipv4Addr {
    let place = CASES
        .iter()
        .position(|listed| *listed == case)
        .unwrap_or_else(|| panic!("{case} is not in CASES"));
    if cfg!(target_os = "linux") {
        Ipv4Addr::new(
            127,
            53,
            245,
            u8::try_from(place + 1).expect("fewer than 255 cases"),
        )
    } else {
        Ipv4Addr::LOCALHOST
    }
}

/// Link addresses on the case's own host, each port held on `127.0.0.1` while this lives.
struct Ports {
    addresses: Vec<SocketAddr>,
    _held: Vec<TcpListener>,
}

fn ports(case: &str, count: usize) -> Ports {
    let own = host_of(case);
    let mut held = (0..count)
        .map(|_| TcpListener::bind("127.0.0.1:0").expect("a loopback port"))
        .collect::<Vec<_>>();
    let addresses = held
        .iter()
        .map(|listener| {
            SocketAddr::new(
                IpAddr::V4(own),
                listener.local_addr().expect("bound").port(),
            )
        })
        .collect();
    if own == Ipv4Addr::LOCALHOST {
        held.clear();
    }
    Ports {
        addresses,
        _held: held,
    }
}

/// A port on `127.0.0.1` nobody listens on now, for an ingress the child binds itself.
fn free_ingress() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    listener.local_addr().expect("bound")
}

/// A running `b10x-spindle`, killed and reaped when dropped; its stdout lines arrive on
/// `lines`, its stderr is collected by a thread.
struct Guard {
    child: Child,
    lines: mpsc::Receiver<String>,
    stdout: std::sync::Arc<std::sync::Mutex<String>>,
    stderr: std::sync::Arc<std::sync::Mutex<String>>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Guard {
    fn pid(&self) -> rustix::process::Pid {
        rustix::process::Pid::from_raw(i32::try_from(self.child.id()).expect("a pid"))
            .expect("a pid above 0")
    }

    fn signal(&self, signal: rustix::process::Signal) {
        rustix::process::kill_process(self.pid(), signal).expect("the signal is sent");
    }

    /// The first stdout line, which must come within `within`.
    fn first_line(&self, within: Duration) -> Value {
        let line = self.lines.recv_timeout(within).unwrap_or_else(|error| {
            panic!(
                "no line within {within:?} ({error}); stderr:\n{}",
                self.err()
            )
        });
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?}: {error}"))
    }

    fn err(&self) -> String {
        self.stderr
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    fn out(&self) -> String {
        self.stdout
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    /// The exit code, which must come within `within`.
    fn ended(&mut self, within: Duration) -> Option<i32> {
        let deadline = Instant::now() + within;
        loop {
            if let Some(status) = self.child.try_wait().expect("observable") {
                // Let the readers take what is left.
                std::thread::sleep(Duration::from_millis(100));
                return status.code();
            }
            assert!(
                Instant::now() < deadline,
                "the process did not end within {within:?}; stdout:\n{}\nstderr:\n{}",
                self.out(),
                self.err()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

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
    let out = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let err = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let kept = std::sync::Arc::clone(&out);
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
    let kept = std::sync::Arc::clone(&err);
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

/// `run --component <component>` of `spec` on `environment`, listening at `listen`.
fn component(
    spec: &str,
    environment: &str,
    name: &str,
    listen: SocketAddr,
    variables: &[(&str, String)],
) -> Command {
    let mut all = vec![
        ("SPINDLE_COMPONENT", name.to_owned()),
        ("SPINDLE_LISTEN", listen.to_string()),
    ];
    all.extend(variables.iter().cloned());
    spindle(&["run", spec, "--environment", environment], &all)
}

fn ingress_variables(ingress: SocketAddr) -> Vec<(&'static str, String)> {
    vec![
        ("SPINDLE_SETTING_INGRESS", ingress.to_string()),
        ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
    ]
}

/// One raw HTTP/1.1 request to `address`, its `Host` and `Authorization` as given; the status,
/// or 0 where none arrived within `within`.
fn status_of(
    address: SocketAddr,
    method: &str,
    path: &str,
    host: &str,
    token: Option<&str>,
    body: &Value,
    within: Duration,
) -> u16 {
    let mut stream = TcpStream::connect(address).expect("the ingress takes a connection");
    let body = body.to_string();
    let authorization = token
        .map(|token| format!("Authorization: Bearer {token}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{authorization}Connection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    stream.set_read_timeout(Some(within)).expect("a timeout");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    String::from_utf8_lossy(&answer)
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0)
}

/// The method and path of `WriteNote` on `pad`'s ingress.
fn write_note_route(input: &Value) -> (String, String) {
    let ir = spindle_spec::load(&root().join(NOTES))
        .expect("notes compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &["pad".to_owned()], None)
        .expect("pad's surface is routed");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "notes.pad.WriteNote")
        .expect("a route for WriteNote");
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
    (route.method.as_str().to_uppercase(), path)
}

/// `run` without `--component` reads `SPINDLE_SETTING_LINK_WITHIN` too, though its help says the
/// bound is "only with `--component`; ignored otherwise": a value the launcher could carry as a
/// placement setting (`link_within = "0"`) stops a plain stdin run with exit 2 before it reads
/// a line. Ignored, the run reads its empty stdin and exits 0, as it does without the variable.
#[test]
fn link_within_is_ignored_without_component() {
    let mut guard = start(spindle(
        &["run", NOTES, "--environment", LAPTOP, "--stdin"],
        &[("SPINDLE_SETTING_LINK_WITHIN", "0".to_owned())],
    ));
    let code = guard.ended(START_WITHIN);
    assert_eq!(
        code,
        Some(0),
        "a run without --component ignores SPINDLE_SETTING_LINK_WITHIN; stderr:\n{}",
        guard.err()
    );
}

/// "Runs one component of any specification": `served-http-cause`, whose one component's
/// external cause the environment binds to an `[http.<name>]` call, is served by `run` on an
/// environment with `channel = in-process`, and runs split under `run --component` on the same
/// document with `channel = tcp` (`story:run-component-answers-external-causes`): each on a stub
/// desk of its own answering `{"holds": true}`, one `probe.approval.Ask` sent to the split
/// `probe`'s ingress is answered with the status and the outcome `approved` the served run
/// answers to the same request, and the split's desk received exactly one `spindle-external/1`
/// request, for `external.probe.approval.Ask.approved`.
#[test]
fn a_cause_bound_to_an_http_call_runs_split() {
    use super::split_causes::{Desk, ask};
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let base = std::fs::read_to_string(root().join(PROCESSES)).expect("the environment");
    let served_desk = Desk::start(200);
    let split_desk = Desk::start(200);
    let document = |channel: &str, desk: &Desk| {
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
            "\n\"external.probe.approval.Ask.approved\" = [\"approval-desk\"]\n\
             \"external.*\" = [\"operator-prompt\"]\n\n[http.approval-desk]\nmethod = \"POST\"\n\
             url = \"{}\"\ntimeout_ms = 1000\n",
            desk.url()
        ));
        text
    };
    let served_environment = dir.path().join("served.toml");
    let split_environment = dir.path().join("split.toml");
    std::fs::write(&served_environment, document("in-process", &served_desk)).expect("written");
    std::fs::write(&split_environment, document("tcp", &split_desk)).expect("written");

    let served = start(spindle(
        &[
            "run",
            HTTP_CAUSE,
            "--environment",
            served_environment.to_str().expect("UTF-8"),
            "--port",
            "0",
        ],
        &[],
    ));
    let line = served.first_line(START_WITHIN);
    let served_address = line["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("the served run listens: {line}"));
    let (served_status, served_answer) = ask(served_address, None);
    assert_eq!(
        served_answer["outcome"], "approved",
        "the served run approves: {served_status} {served_answer}"
    );

    let ingress = free_ingress();
    let split = start(component(
        HTTP_CAUSE,
        split_environment.to_str().expect("UTF-8"),
        "probe",
        "127.0.0.1:0".parse().expect("an address"),
        &ingress_variables(ingress),
    ));
    let line = split.first_line(START_WITHIN);
    assert!(
        line.get("listening").is_some(),
        "run --component probe listens: {line}; stderr:\n{}",
        split.err()
    );
    let (status, answer) = ask(ingress, Some(TOKEN));
    assert_eq!(
        (status, &answer["outcome"]),
        (served_status, &served_answer["outcome"]),
        "the split probe answers as the served run: {answer}; stderr:\n{}",
        split.err()
    );
    let received = split_desk.received();
    assert_eq!(received.len(), 1, "exactly one request: {received:?}");
    assert_eq!(received[0]["format"], "spindle-external/1", "{received:?}");
    assert_eq!(
        received[0]["capability"], "external.probe.approval.Ask.approved",
        "{received:?}"
    );
}

/// D7: SIGINT while `shelf` waits for the link from `pad` exits 130.
#[test]
fn sigint_while_awaiting_a_link_exits_130() {
    let ports = ports("sigint_while_awaiting_a_link_exits_130", 1);
    let mut shelf = start(component(
        NOTES,
        PROCESSES,
        "shelf",
        ports.addresses[0],
        &[],
    ));
    let line = shelf.first_line(START_WITHIN);
    assert!(line.get("listening").is_some(), "{line}");
    shelf.signal(rustix::process::Signal::INT);
    assert_eq!(
        shelf.ended(END_WITHIN),
        Some(130),
        "stderr:\n{}",
        shelf.err()
    );
}

/// D7: SIGTERM while `pad` retries its connection to a `shelf` that never listens exits 143.
#[test]
fn sigterm_while_connecting_exits_143() {
    let ports = ports("sigterm_while_connecting_exits_143", 2);
    let mut variables = ingress_variables(free_ingress());
    variables.push(("SPINDLE_PEER_SHELF", ports.addresses[1].to_string()));
    let mut pad = start(component(
        NOTES,
        PROCESSES,
        "pad",
        ports.addresses[0],
        &variables,
    ));
    let line = pad.first_line(START_WITHIN);
    assert!(line.get("listening").is_some(), "{line}");
    std::thread::sleep(Duration::from_millis(300));
    pad.signal(rustix::process::Signal::TERM);
    assert_eq!(pad.ended(END_WITHIN), Some(143), "stderr:\n{}", pad.err());
}

/// The help: "a peer not reached or not linked within it exits 1 naming the peer". `shelf`
/// with `--link-within 1` and no `pad` ends within a few seconds, exit 1, naming `pad`.
#[test]
fn a_peer_that_never_links_is_named_within_link_within() {
    let ports = ports("a_peer_that_never_links_is_named_within_link_within", 1);
    let mut command = component(NOTES, PROCESSES, "shelf", ports.addresses[0], &[]);
    command.args(["--link-within", "1"]);
    let started = Instant::now();
    let mut shelf = start(command);
    let code = shelf.ended(END_WITHIN);
    let took = started.elapsed();
    assert_eq!(code, Some(1), "stderr:\n{}", shelf.err());
    assert!(
        shelf.err().contains("pad"),
        "the refusal names pad:\n{}",
        shelf.err()
    );
    assert!(
        took < END_WITHIN,
        "the 1 s bound ended the wait in {took:?}"
    );
}

/// D2: before every link is up, the guarded ingress still refuses a request without the token
/// (401) and one with a foreign `Host` (403) at once, and answers the right one only later.
#[test]
fn the_ingress_is_guarded_before_every_link_is_up() {
    let ports = ports("the_ingress_is_guarded_before_every_link_is_up", 2);
    let ingress = free_ingress();
    let mut variables = ingress_variables(ingress);
    variables.push(("SPINDLE_PEER_SHELF", ports.addresses[1].to_string()));
    let mut pad = start(component(
        NOTES,
        PROCESSES,
        "pad",
        ports.addresses[0],
        &variables,
    ));
    let line = pad.first_line(START_WITHIN);
    assert!(line.get("listening").is_some(), "{line}");
    let input = json!({"note_id": "n1", "text": "guarded"});
    let (method, path) = write_note_route(&input);
    let own = format!("127.0.0.1:{}", ingress.port());
    let short = Duration::from_secs(3);
    let without_token = status_of(ingress, &method, &path, &own, None, &input, short);
    assert_eq!(without_token, 401, "no token; stderr:\n{}", pad.err());
    let foreign = status_of(
        ingress,
        &method,
        &path,
        "example.invalid",
        Some(TOKEN),
        &input,
        short,
    );
    assert_eq!(foreign, 403, "a foreign Host; stderr:\n{}", pad.err());
    let wrong = status_of(ingress, &method, &path, &own, Some("wrong"), &input, short);
    assert_eq!(wrong, 401, "a wrong token; stderr:\n{}", pad.err());
    pad.signal(rustix::process::Signal::TERM);
    assert_eq!(pad.ended(END_WITHIN), Some(143), "stderr:\n{}", pad.err());
}

/// D7, on a specification whose events go one way (`pad` to `shelf`): once linked, `shelf`
/// killed makes `pad` exit 1 naming `shelf`; in a second pair, `pad` killed makes `shelf` exit 1
/// naming `pad`.
#[test]
fn a_closed_link_ends_both_ends_naming_the_peer() {
    let ports = ports("a_closed_link_ends_both_ends_naming_the_peer", 4);
    for (killed, survivor) in [("shelf", "pad"), ("pad", "shelf")] {
        let pair = if killed == "shelf" { 0 } else { 2 };
        let (pad_address, shelf_address) = (ports.addresses[pair], ports.addresses[pair + 1]);
        let ingress = free_ingress();
        let mut variables = ingress_variables(ingress);
        variables.push(("SPINDLE_PEER_SHELF", shelf_address.to_string()));
        let mut pad = start(component(NOTES, PROCESSES, "pad", pad_address, &variables));
        let mut shelf = start(component(NOTES, PROCESSES, "shelf", shelf_address, &[]));
        let input = json!({"note_id": "n1", "text": "linked"});
        let (method, path) = write_note_route(&input);
        let own = format!("127.0.0.1:{}", ingress.port());
        let deadline = Instant::now() + START_WITHIN;
        let status = loop {
            let status = TcpStream::connect(ingress).ok().map(|_| {
                let left = deadline.saturating_duration_since(Instant::now());
                status_of(ingress, &method, &path, &own, Some(TOKEN), &input, left)
            });
            if let Some(status) = status {
                break status;
            }
            assert!(Instant::now() < deadline, "pad's ingress never listened");
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(
            (200..300).contains(&status),
            "WriteNote answered {status}; pad:\n{}\nshelf:\n{}",
            pad.err(),
            shelf.err()
        );
        let (gone, left) = if killed == "shelf" {
            (&mut shelf, &mut pad)
        } else {
            (&mut pad, &mut shelf)
        };
        gone.signal(rustix::process::Signal::KILL);
        let _ = gone.ended(END_WITHIN);
        let code = left.ended(END_WITHIN);
        assert_eq!(
            code,
            Some(1),
            "{survivor} after {killed} was killed; stderr:\n{}",
            left.err()
        );
        assert!(
            left.err().contains(killed),
            "{survivor} names {killed}:\n{}",
            left.err()
        );
    }
}

/// The help: "Its state is kept in a temporary directory removed when it ends". `shelf` run with
/// `TMPDIR` set to a directory of the case and ended by SIGTERM leaves that directory empty.
#[test]
fn the_state_directory_is_removed_on_sigterm() {
    let ports = ports("the_state_directory_is_removed_on_sigterm", 1);
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut command = component(NOTES, PROCESSES, "shelf", ports.addresses[0], &[]);
    command.env("TMPDIR", dir.path());
    let mut shelf = start(command);
    let line = shelf.first_line(START_WITHIN);
    assert!(line.get("listening").is_some(), "{line}");
    let held = std::fs::read_dir(dir.path()).expect("listed").count();
    assert!(held > 0, "the state directory is in TMPDIR while it runs");
    shelf.signal(rustix::process::Signal::TERM);
    assert_eq!(
        shelf.ended(END_WITHIN),
        Some(143),
        "stderr:\n{}",
        shelf.err()
    );
    let left = std::fs::read_dir(dir.path())
        .expect("listed")
        .map(|entry| entry.expect("an entry").path())
        .collect::<Vec<_>>();
    assert!(left.is_empty(), "left behind: {left:?}");
}

/// D4: an environment document with a `[seed]` table is refused by `run --component` with exit 1
/// naming the table and the command, before anything listens.
#[test]
fn a_seed_table_is_refused_by_run_component() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut text = std::fs::read_to_string(root().join(PROCESSES)).expect("the environment");
    text.push_str("\n[seed]\nfile = \"seed.json\"\n");
    let environment = dir.path().join("seeded.toml");
    std::fs::write(&environment, text).expect("written");
    let mut shelf = start(component(
        NOTES,
        environment.to_str().expect("UTF-8"),
        "shelf",
        "127.0.0.1:0".parse().expect("an address"),
        &[],
    ));
    assert_eq!(
        shelf.ended(START_WITHIN),
        Some(1),
        "stderr:\n{}",
        shelf.err()
    );
    for named in ["[seed]", "run --component"] {
        assert!(
            shelf.err().contains(named),
            "names {named}:\n{}",
            shelf.err()
        );
    }
    assert!(!shelf.out().contains("listening"), "{}", shelf.out());
}
