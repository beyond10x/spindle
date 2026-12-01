//! Adversary cases of wave 55, unit U1 (`story:front-ingress`): `run --front` and the
//! trusted-caller flags of `run --component`, attacked where the unit's own cases say nothing.
//!
//! Every case binds on loopback only, makes no model call and ends within its bound. The binary
//! under attack is this build's `b10x-spindle`, or the one `ADVERSARY_W55_U1_BIN` names, so that a
//! mutant built elsewhere can be run against the same cases.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The bound of every wait for a process or an answer.
const WITHIN: Duration = Duration::from_secs(30);
const SPLIT: &str = "crates/spindle-cli/tests/fixtures/front-split";
const SPLIT_ENVIRONMENT: &str = "crates/spindle-cli/tests/fixtures/front-split/environment.toml";
const RALLY: &str = "examples/rally/ess";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const TOKEN: &str = "adversary-w55-front-token";
const ENTRY: &str = "7c1a2b3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
const MAKE: &str = "porch.ledger.MakeEntry";
const VISITS: &str = "porch.visit.Visits";
const MADE: &str = r#"{"outcome":"made","published":[]}"#;
const LISTED: &str = r#"{"rows":[]}"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// The binary under attack.
fn binary() -> PathBuf {
    std::env::var_os("ADVERSARY_W55_U1_BIN").map_or_else(
        || PathBuf::from(env!("CARGO_BIN_EXE_b10x-spindle")),
        PathBuf::from,
    )
}

/// `b10x-spindle` with `arguments`, from the workspace, with no `SPINDLE_` or `CLOUDSPEC_ESS_`
/// variable but `variables`.
fn spindle(arguments: &[&str], variables: &[(&str, String)]) -> Command {
    let mut command = Command::new(binary());
    command.current_dir(root()).args(arguments);
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if text.starts_with("SPINDLE_") || text.starts_with("CLOUDSPEC_ESS_") {
            command.env_remove(name);
        }
    }
    for (name, value) in variables {
        command.env(name, value);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// The method and path of `operation`'s route on `component` of the fixture, each path variable
/// filled from `input`.
fn route(component: &str, operation: &str, input: &Value) -> (String, String) {
    let ir = spindle_spec::load(&root().join(SPLIT))
        .expect("the fixture compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &[component.to_owned()], None)
        .expect("the component's surface");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == operation)
        .unwrap_or_else(|| panic!("a route for {operation}"));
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

/// A running front, killed and reaped when dropped.
struct Front {
    child: Child,
    address: SocketAddr,
    stderr: mpsc::Receiver<String>,
}

impl Drop for Front {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Front {
    /// `run <front-split> --front` with `flags`, each component at its address; it must listen.
    fn start(desk: SocketAddr, ledger: SocketAddr, flags: &[&str]) -> Self {
        let mut arguments = vec!["run", SPLIT, "--environment", SPLIT_ENVIRONMENT, "--front"];
        arguments.extend_from_slice(flags);
        let mut child = spindle(
            &arguments,
            &[
                ("SPINDLE_INGRESS_OF_DESK", desk.to_string()),
                ("SPINDLE_INGRESS_OF_LEDGER", ledger.to_string()),
                ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
            ],
        )
        .spawn()
        .expect("b10x-spindle starts");
        let stdout = child.stdout.take().expect("stdout is piped");
        let mut stderr = child.stderr.take().expect("stderr is piped");
        let (line_sent, line) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = BufReader::new(stdout).read_line(&mut text);
            let _ = line_sent.send(text);
        });
        let (stderr_sent, stderr_text) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            let _ = stderr_sent.send(text);
        });
        let line = line.recv_timeout(WITHIN).unwrap_or_default();
        let ready: Value = serde_json::from_str(&line).unwrap_or_else(|_| {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "the front did not listen: {line:?}\n{}",
                stderr_text.recv_timeout(WITHIN).unwrap_or_default()
            )
        });
        let address = ready["listening"]
            .as_str()
            .and_then(|address| address.parse().ok())
            .unwrap_or_else(|| panic!("no address: {ready}"));
        Self {
            child,
            address,
            stderr: stderr_text,
        }
    }

    /// Stops the front and answers what it wrote on stderr.
    fn stopped(&mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.stderr.recv_timeout(WITHIN).unwrap_or_default()
    }
}

/// One request on its own connection: its status and body; status `0` where no answer came.
fn request(
    address: SocketAddr,
    target: (&str, &str),
    body: Option<&str>,
    within: Duration,
) -> (u16, Vec<u8>) {
    request_with(address, target, &[], body, within)
}

/// [`request`] with `headers` added.
fn request_with(
    address: SocketAddr,
    (method, target): (&str, &str),
    headers: &[(&str, &str)],
    body: Option<&str>,
    within: Duration,
) -> (u16, Vec<u8>) {
    let Ok(mut stream) = TcpStream::connect(address) else {
        return (0, Vec::new());
    };
    stream.set_read_timeout(Some(within)).expect("a timeout");
    let body = body.unwrap_or_default();
    let typed = if body.is_empty() {
        ""
    } else {
        "Content-Type: application/json\r\n"
    };
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let _ = write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{typed}{extra}\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let split = answer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap_or(answer.len());
    let head = String::from_utf8_lossy(&answer[..split]).into_owned();
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    let body = answer.get(split + 4..).unwrap_or_default().to_vec();
    (status, body)
}

/// A `MakeEntry` sent to `address`, routed to ledger.
fn make_entry(address: SocketAddr, within: Duration) -> (u16, Vec<u8>) {
    let input = json!({"entry_id": ENTRY, "note": "n"});
    let (method, path) = route("ledger", MAKE, &input);
    request(address, (&method, &path), Some(&input.to_string()), within)
}

/// A `Visits` read sent to `address`, routed to desk.
fn visits(address: SocketAddr, within: Duration) -> (u16, Vec<u8>) {
    let (method, path) = route("desk", VISITS, &json!({}));
    request(address, (&method, &path), None, within)
}

/// One refused start: what it is, its arguments, its variables and what its error names.
type Refused<'a> = (&'a str, Vec<&'a str>, &'a [(&'a str, String)], &'a str);

/// What a stub component answers.
#[derive(Clone)]
enum Stubbed {
    /// This status and these body bytes.
    Answer(u16, Arc<Vec<u8>>),
    /// The answer, once the case releases it.
    Held(Arc<Mutex<mpsc::Receiver<()>>>, u16, &'static str),
}

/// A loopback listener standing in for a component: it reads each request whole, counts it, and
/// answers as stubbed.
struct Stub {
    address: SocketAddr,
    requests: Arc<AtomicUsize>,
}

impl Stub {
    fn start(stubbed: Stubbed) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the stub binds");
        let address = listener.local_addr().expect("an address");
        let requests = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let (counted, stubbed) = (Arc::clone(&counted), stubbed.clone());
                std::thread::spawn(move || answer(stream, &counted, &stubbed));
            }
        });
        Self { address, requests }
    }

    fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

fn answer(stream: TcpStream, counted: &AtomicUsize, stubbed: &Stubbed) {
    let _ = stream.set_read_timeout(Some(WITHIN));
    let mut reader = BufReader::new(stream);
    let mut length = 0usize;
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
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
    counted.fetch_add(1, Ordering::SeqCst);
    let mut stream = reader.into_inner();
    let (status, body) = match stubbed {
        Stubbed::Answer(status, body) => (*status, body.as_slice()),
        Stubbed::Held(release, status, body) => {
            let _ = release.lock().expect("the release").recv_timeout(WITHIN);
            (*status, body.as_bytes())
        }
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} Stubbed\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

/// An address on loopback nothing listens on.
fn dead() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("bound")
}

/// Waits at most `within` for `condition`, polling every 10 ms.
fn until(within: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + within;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The help: "SIGINT or SIGTERM drains the requests under way for up to `--drain` seconds and
/// exits 130 or 143". A forward under way when SIGTERM arrives is waited for: the front is still
/// running 3 s later (past the listener's 2 s close grace), its client then gets the component's
/// answer once the component gives it, and the front exits 143. No case of the unit sends the
/// front a signal, so a front that closes at once on a signal, dropping the forwards under way,
/// stays green there.
#[test]
fn adversary_w55_u1_a_signal_waits_for_the_forward_under_way() {
    let (release, released) = mpsc::channel();
    let ledger = Stub::start(Stubbed::Held(Arc::new(Mutex::new(released)), 201, MADE));
    let mut front = Front::start(dead(), ledger.address, &[]);
    let address = front.address;
    let held = std::thread::spawn(move || make_entry(address, WITHIN));
    assert!(
        until(WITHIN, || ledger.requests() == 1),
        "ledger received the forward\n{}",
        front.stopped()
    );
    rustix::process::kill_process(
        rustix::process::Pid::from_child(&front.child),
        rustix::process::Signal::TERM,
    )
    .expect("SIGTERM is sent");
    // The front has taken the signal once it stops being ready.
    assert!(
        until(WITHIN, || {
            request(address, ("GET", "/__spindle/ready"), None, WITHIN).0 != 200
        }),
        "the front stops being ready after SIGTERM"
    );
    let ended_early = until(Duration::from_secs(3), || {
        front.child.try_wait().ok().flatten().is_some()
    });
    let _ = release.send(());
    let answered = held.join().expect("the held request returns");
    assert!(
        !ended_early,
        "the front exited within 3 s of SIGTERM while a forward was under way (default --drain \
         20); its client got {answered:?}"
    );
    assert_eq!(
        (answered.0, String::from_utf8_lossy(&answered.1).as_ref()),
        (201, MADE),
        "the forward under way is answered during the drain"
    );
    let mut status = None;
    assert!(
        until(WITHIN, || {
            status = front.child.try_wait().ok().flatten();
            status.is_some()
        }),
        "the front exits once the forward is answered"
    );
    assert_eq!(status.and_then(|status| status.code()), Some(143));
}

/// D5: "No answer within the front's request time gets the listener's own `504`, and the late
/// answer is dropped." With `--request-timeout 1` and ledger holding its answer, the request
/// routed to ledger is answered `504` within a few seconds, and desk still answers afterwards.
/// No case of the unit sets the request time or reads a `504`.
#[test]
fn adversary_w55_u1_a_component_past_the_request_time_answers_504() {
    let (release, released) = mpsc::channel();
    let desk = Stub::start(Stubbed::Answer(200, Arc::new(LISTED.as_bytes().to_vec())));
    let ledger = Stub::start(Stubbed::Held(Arc::new(Mutex::new(released)), 201, MADE));
    let mut front = Front::start(desk.address, ledger.address, &["--request-timeout", "1"]);
    let started = Instant::now();
    let (status, body) = make_entry(front.address, Duration::from_secs(10));
    let took = started.elapsed();
    let _ = release.send(());
    assert_eq!(
        status,
        504,
        "{}\n{}",
        String::from_utf8_lossy(&body),
        front.stopped()
    );
    assert!(took < Duration::from_secs(5), "504 after {took:?}");
    let (status, body) = visits(front.address, WITHIN);
    assert_eq!((status, body.as_slice()), (200, LISTED.as_bytes()));
}

/// The outcome: "The answer is the component's answer: the same status and the same body bytes";
/// the help: "The answer is the component's: its status and its body as it came". A view answer
/// of 17 MiB, which a served run writes whole, comes back from the front as `502` with
/// `"committed": "unknown"` (`ANSWER_LIMIT`, 16 MiB, named in no document).
#[test]
fn adversary_w55_u1_an_answer_over_16_mib_is_relayed() {
    let rows = "a".repeat(17 << 20);
    let body = format!(r#"{{"rows":["{rows}"]}}"#).into_bytes();
    let length = body.len();
    let desk = Stub::start(Stubbed::Answer(200, Arc::new(body)));
    let mut front = Front::start(desk.address, dead(), &[]);
    let (status, answered) = visits(front.address, WITHIN);
    let shown = String::from_utf8_lossy(&answered[..answered.len().min(300)]).into_owned();
    assert_eq!(
        (status, answered.len()),
        (200, length),
        "the front relays desk's {length}-byte answer: {shown}\n{}",
        front.stopped()
    );
}

/// The `run --component` help: "One of the two flags without the other exits 1, and so does either
/// on a component that is not reached over the network" (`component::trusting`, and the check in
/// `component::run`). No case of the unit runs any of these.
#[test]
fn adversary_w55_u1_a_component_trusting_flag_alone_exits_1() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let secret = dir.path().join("secret");
    std::fs::write(&secret, "component-secret\n").expect("the secret file");
    let secret = secret.to_str().expect("a UTF-8 path");
    let deadline = Instant::now() + WITHIN;
    let ingress = vec![
        ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
        ("SPINDLE_SETTING_INGRESS", dead().to_string()),
        ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
    ];
    let peers = vec![
        ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
        ("SPINDLE_PEER_RALLY_TABLE", "127.0.0.1:9".to_owned()),
        ("SPINDLE_PEER_RALLY_PLAYER_EAST", "127.0.0.1:9".to_owned()),
    ];
    let cases: [Refused<'_>; 4] = [
        (
            "the header without the secret",
            vec![
                "run",
                SPLIT,
                "--environment",
                SPLIT_ENVIRONMENT,
                "--component",
                "desk",
                "--trusted-caller-header",
                "Spindle-Caller",
            ],
            &ingress,
            "--trusted-caller-secret",
        ),
        (
            "the secret without the header",
            vec![
                "run",
                SPLIT,
                "--environment",
                SPLIT_ENVIRONMENT,
                "--component",
                "desk",
                "--trusted-caller-secret",
                secret,
            ],
            &ingress,
            "without --trusted-caller-header",
        ),
        (
            "the secret header alone",
            vec![
                "run",
                SPLIT,
                "--environment",
                SPLIT_ENVIRONMENT,
                "--component",
                "desk",
                "--trusted-caller-secret-header",
                "X-Front-Secret",
            ],
            &ingress,
            "without --trusted-caller-header",
        ),
        (
            "both on a component not reached over the network",
            vec![
                "run",
                RALLY,
                "--environment",
                PROCESSES,
                "--component",
                "rally-player-west",
                "--trusted-caller-header",
                "Spindle-Caller",
                "--trusted-caller-secret",
                secret,
            ],
            &peers,
            "not reached over the network",
        ),
    ];
    for (case, arguments, variables, named) in cases {
        let mut child = spindle(&arguments, variables)
            .spawn()
            .expect("b10x-spindle starts");
        let mut status = None;
        let ended = until(deadline.saturating_duration_since(Instant::now()), || {
            status = child.try_wait().ok().flatten();
            status.is_some()
        });
        if !ended {
            let _ = child.kill();
            let _ = child.wait();
        }
        let mut stdout = String::new();
        let mut stderr = String::new();
        if let Some(mut out) = child.stdout.take() {
            let _ = out.read_to_string(&mut stdout);
        }
        if let Some(mut err) = child.stderr.take() {
            let _ = err.read_to_string(&mut stderr);
        }
        assert!(
            ended,
            "{case}: it ran on\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert_eq!(
            status.and_then(|status| status.code()),
            Some(1),
            "{case}\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(stderr.contains(named), "{case}: names {named:?}: {stderr}");
        assert!(stdout.is_empty(), "{case}: nothing ran: {stdout}");
    }
}

/// The `RunComponent` doc and the `run` help: `--trusted-caller-header`, `--trusted-caller-secret`
/// and `--trusted-caller-secret-header` "have its ingress trust the caller a front sends it". The
/// front sends its secret in `Spindle-Proxy-Secret` only, and has no flag to name another header,
/// so desk started with `--trusted-caller-secret-header X-Front-Secret` refuses every caller the
/// front proves: a `RecordVisit` with the proof of `Member` comes back `403` naming no actor.
/// The component accepts the flag and starts; nothing says it cannot be reached.
#[test]
fn adversary_w55_u1_a_component_naming_its_secret_header_trusts_the_front() {
    const CLIENT: &str = "adversary-client-secret";
    const FRONTING: &str = "adversary-front-secret";
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let client_secret = dir.path().join("client");
    std::fs::write(&client_secret, format!("{CLIENT}\n")).expect("the client secret");
    let front_secret = dir.path().join("front");
    std::fs::write(&front_secret, format!("{FRONTING}\n")).expect("the front secret");
    let (client_secret, front_secret) = (
        client_secret.to_str().expect("UTF-8"),
        front_secret.to_str().expect("UTF-8"),
    );
    let mut launcher = spindle_target::ProcessLauncher::new(dir.path().join("consoles"))
        .with_grace(Duration::from_secs(5));
    let mut args = vec![
        "run".to_owned(),
        root().join(SPLIT).display().to_string(),
        "--environment".to_owned(),
        root().join(SPLIT_ENVIRONMENT).display().to_string(),
    ];
    args.extend(
        [
            "--trusted-caller-header",
            "Spindle-Caller",
            "--trusted-caller-secret",
            front_secret,
            "--trusted-caller-secret-header",
            "X-Front-Secret",
        ]
        .map(str::to_owned),
    );
    let link = TcpListener::bind("127.0.0.1:0").expect("a link listener");
    let link_address = link.local_addr().expect("bound");
    let ingress = TcpListener::bind("127.0.0.1:0").expect("an ingress listener");
    let desk = ingress.local_addr().expect("bound");
    let plan = spindle_target::LaunchPlan {
        instance_id: "desk-0".to_owned(),
        component: "desk".to_owned(),
        settings: vec![
            ("ingress".to_owned(), desk.to_string()),
            ("ingress_token".to_owned(), TOKEN.to_owned()),
        ],
        artifact: spindle_target::Artifact::HostBinary {
            path: binary(),
            args,
        },
        request: spindle_target::Resources::default(),
        listen: link_address,
        peers: Vec::new(),
    };
    launcher.hand(&plan.instance_id, link, Some(ingress));
    let _running = spindle_target::Launcher::launch(&mut launcher, &plan).expect("desk starts");
    let mut front = Front::start(
        desk,
        dead(),
        &[
            "--trusted-caller-header",
            "X-Caller",
            "--trusted-caller-secret",
            client_secret,
            "--front-secret",
            front_secret,
        ],
    );
    let member = json!({"actor": "porch.visit.Member", "caller": {"person_id": ENTRY}}).to_string();
    let input = json!({"visit_id": ENTRY});
    let (method, path) = route("desk", "porch.visit.RecordVisit", &input);
    let (status, body) = request_with(
        front.address,
        (&method, &path),
        &[("X-Caller", &member), ("Spindle-Proxy-Secret", CLIENT)],
        Some(&input.to_string()),
        left(),
    );
    let body = String::from_utf8_lossy(&body).into_owned();
    assert!(
        (200..300).contains(&status),
        "a RecordVisit proven at the front commits on desk started with \
         --trusted-caller-secret-header: {status} {body}\n{}",
        front.stopped()
    );
}
