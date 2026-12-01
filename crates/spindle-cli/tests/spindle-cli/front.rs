//! `run --front` (`story:front-ingress`): one process in front of a split run, serving every
//! command and view of the components reached over the network and forwarding each request to the
//! process of the component whose surface carries the route.
//!
//! The caller cases use the fixture `tests/fixtures/front-split`: `desk` records a visit for the
//! person each request proves (`porch.visit.RecordVisit` reads `{caller: person_id}`), keeps a log
//! only `Auditor` may read (`VisitLog`) and a list anyone may read (`Visits`); `ledger` makes an
//! entry for any caller (`porch.ledger.MakeEntry` reads no caller). A stub component is a listener
//! the case binds that records each request and answers what the case gives it.
//!
//! Every listener binds on loopback, every process a case starts is killed when its guard drops,
//! and every wait is bounded by [`START_WITHIN`]; no case waits on a fixed sleep.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use spindle_target::{Artifact, LaunchPlan, Launcher, Peer, ProcessLauncher, Resources};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a process may take to listen or to end refused, and a request to be answered.
pub(super) const START_WITHIN: Duration = Duration::from_secs(30);
/// How long the case's launcher gives an instance between `SIGTERM` and `SIGKILL`.
pub(super) const STOP_GRACE: Duration = Duration::from_secs(5);
/// How long the launcher waits for each instance still running when it is dropped.
const DROP_GRACE: Duration = Duration::from_secs(1);
const _: () = assert!(
    START_WITHIN.as_secs() + 4 * DROP_GRACE.as_secs() < KILL.as_secs(),
    "each case waits under one deadline and drops at most three instances and the front, below \
     the runner's kill"
);
/// How many `Tick` commands the rally case sends after `OpenMatch`.
const TICKS: usize = 8;

const SPLIT: &str = "crates/spindle-cli/tests/fixtures/front-split";
const SPLIT_ENVIRONMENT: &str = "crates/spindle-cli/tests/fixtures/front-split/environment.toml";
const RALLY: &str = "examples/rally/ess";
const LAPTOP: &str = "examples/environments/laptop.toml";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
pub(super) const TOKEN: &str = "front-ingress-token";
const DESK: &str = "desk";
const LEDGER: &str = "ledger";
const RECORD: &str = "porch.visit.RecordVisit";
const LOG: &str = "porch.visit.VisitLog";
const VISITS: &str = "porch.visit.Visits";
const MAKE: &str = "porch.ledger.MakeEntry";
const MEMBER: &str = "porch.visit.Member";
const AUDITOR: &str = "porch.visit.Auditor";
const PERSON: &str = "0f1e2d3c-4b5a-4968-8776-a5b4c3d2e1f0";
const VISIT: &str = "5b2d8f14-3c6a-4e7b-9d1f-2a3b4c5d6e7f";
const ENTRY: &str = "7c1a2b3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
/// The secret the client's proxy presents to the front (`--trusted-caller-secret`).
const CLIENT_SECRET: &str = "front-client-secret-1";
/// The secret the front presents to each component (`--front-secret`).
const FRONT_SECRET: &str = "front-to-component-secret-2";

pub(super) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// The method and path of `operation`'s route on `component`, each path variable filled from
/// `input`.
pub(super) fn route(
    spec: &str,
    component: &str,
    operation: &str,
    input: &Value,
) -> (String, String) {
    let ir = spindle_spec::load(&root().join(spec))
        .expect("the specification compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &[component.to_owned()], None)
        .expect("the component's surface is routed");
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

/// One HTTP/1.1 answer: its status, its `Content-Type` and its body as sent.
#[derive(Debug)]
pub(super) struct Answered {
    pub(super) status: u16,
    content_type: Option<String>,
    pub(super) body: String,
}

impl Answered {
    pub(super) fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("{self:?} is not JSON: {error}"))
    }
}

/// One request on its own connection to `address`, each of `headers` sent as given, answered
/// within `within`.
pub(super) fn request(
    address: SocketAddr,
    (method, target): (&str, &str),
    headers: &[(&str, &str)],
    body: Option<&str>,
    within: Duration,
) -> Answered {
    let mut stream = TcpStream::connect(address).expect("the listener takes a connection");
    stream
        .set_read_timeout(Some(within))
        .expect("a read timeout");
    let body = body.unwrap_or_default();
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{extra}\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    let content_type = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-type")
            .then(|| value.trim().to_owned())
    });
    Answered {
        status,
        content_type,
        body: body.to_owned(),
    }
}

/// [`request`] of `operation` on `component` of the fixture with `input` as its JSON body (none
/// for a view), as `route` places it.
fn operation(
    address: SocketAddr,
    component: &str,
    name: &str,
    input: &Value,
    headers: &[(&str, &str)],
    within: Duration,
) -> Answered {
    let (method, path) = route(SPLIT, component, name, input);
    let body = (method != "GET").then(|| input.to_string());
    let mut headers = headers.to_vec();
    if body.is_some() {
        headers.push(("Content-Type", "application/json"));
    }
    request(address, (&method, &path), &headers, body.as_deref(), within)
}

/// The proof of `actor` with `caller` as the client's proxy sends it to a proving front.
fn proof(actor: &str, caller: &Value) -> String {
    json!({"actor": actor, "caller": caller}).to_string()
}

/// A child process killed and reaped when dropped.
pub(super) struct Guard(pub(super) Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `b10x-spindle` with `arguments`, run from the workspace with no `SPINDLE_` variable but
/// `variables`.
pub(super) fn spindle(arguments: &[&str], variables: &[(&str, String)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command.current_dir(root()).args(arguments);
    for (name, _) in std::env::vars_os() {
        let name_text = name.to_string_lossy();
        if name_text.starts_with("SPINDLE_") || name_text.starts_with("CLOUDSPEC_ESS_") {
            command.env_remove(name);
        }
    }
    for (name, value) in variables {
        command.env(name, value);
    }
    command
}

/// A served process: `run` or `run --front`, listening at `address`; killed when dropped.
struct Listening {
    child: Guard,
    address: SocketAddr,
    stderr: mpsc::Receiver<String>,
}

impl Listening {
    /// Stops the process and answers what it wrote on stderr, for a failing assertion's message.
    fn stopped(&mut self) -> String {
        let _ = self.child.0.kill();
        let _ = self.child.0.wait();
        self.stderr.recv_timeout(START_WITHIN).unwrap_or_default()
    }
}

/// Starts `command` and waits at most `within` for its listening line; the exit code, stdout and
/// stderr where it ends without one.
fn listening(
    mut command: Command,
    within: Duration,
) -> Result<Listening, (Option<i32>, String, String)> {
    let mut child = Guard(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts"),
    );
    let stdout = child.0.stdout.take().expect("stdout is piped");
    let mut stderr = child.0.stderr.take().expect("stderr is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let mut rest = String::new();
        if line.is_empty() {
            let _ = reader.read_to_string(&mut rest);
        }
        let _ = sender.send((line, rest));
    });
    let (errors, error_text) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        let _ = errors.send(text);
    });
    let (line, rest) = receiver
        .recv_timeout(within)
        .unwrap_or_else(|error| panic!("b10x-spindle printed no line within {within:?}: {error}"));
    if line.is_empty() {
        let status = child.0.wait().expect("the process is reaped");
        let stderr = error_text.recv_timeout(within).unwrap_or_default();
        return Err((status.code(), rest, stderr));
    }
    let ready: Value =
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?} is not JSON: {error}"));
    let address = ready["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("no address is named: {ready}"));
    Ok(Listening {
        child,
        address,
        stderr: error_text,
    })
}

/// `run <spec> --environment <environment> --front`, `flags` added, the variables `variables`
/// set; it must listen within `within`.
fn front(
    spec: &str,
    environment: &str,
    flags: &[&str],
    variables: &[(&str, String)],
    within: Duration,
) -> Listening {
    let mut arguments = vec!["run", spec, "--environment", environment, "--front"];
    arguments.extend_from_slice(flags);
    listening(spindle(&arguments, variables), within)
        .unwrap_or_else(|ended| panic!("the front ended before listening: {ended:?}"))
}

/// The variables a front of the fixture reads: each component's ingress and the token.
fn split_variables(desk: SocketAddr, ledger: SocketAddr) -> Vec<(&'static str, String)> {
    vec![
        ("SPINDLE_INGRESS_OF_DESK", desk.to_string()),
        ("SPINDLE_INGRESS_OF_LEDGER", ledger.to_string()),
        ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
    ]
}

/// An address on loopback nothing listens on: a port the system chose, let go.
pub(super) fn dead_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .expect("a loopback port")
        .local_addr()
        .expect("bound")
}

/// What a stub component answers each request it reads whole.
#[derive(Clone)]
enum Stubbed {
    /// This status and body, written as given, as `application/json`.
    Answer(u16, &'static str),
    /// Nothing: the connection is closed once the request is read.
    Cut,
    /// `Answer`, once the case releases it on the channel.
    Held(Arc<Mutex<mpsc::Receiver<()>>>, u16, &'static str),
}

/// One request a stub read: its request line, its headers in lowercase names, and its body.
#[derive(Debug, Clone)]
struct Received {
    line: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Received {
    fn all(&self, name: &str) -> Vec<&str> {
        self.headers
            .iter()
            .filter(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
            .collect()
    }
}

/// A stub component: a loopback listener recording every connection and request it takes.
struct Stub {
    address: SocketAddr,
    connections: Arc<AtomicUsize>,
    received: Arc<Mutex<Vec<Received>>>,
}

impl Stub {
    fn start(stubbed: Stubbed) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the stub binds");
        let address = listener.local_addr().expect("the stub has an address");
        let connections = Arc::new(AtomicUsize::new(0));
        let received = Arc::new(Mutex::new(Vec::new()));
        let (counted, recorded) = (Arc::clone(&connections), Arc::clone(&received));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                counted.fetch_add(1, Ordering::SeqCst);
                let (recorded, stubbed) = (Arc::clone(&recorded), stubbed.clone());
                std::thread::spawn(move || stub_answer(stream, &recorded, &stubbed));
            }
        });
        Self {
            address,
            connections,
            received,
        }
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    fn received(&self) -> Vec<Received> {
        self.received.lock().expect("the stub's record").clone()
    }
}

/// Reads one request from `stream`, records it, and answers it as `stubbed` says.
fn stub_answer(stream: TcpStream, recorded: &Mutex<Vec<Received>>, stubbed: &Stubbed) {
    let _ = stream.set_read_timeout(Some(START_WITHIN));
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() {
            return;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let length = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    recorded.lock().expect("the stub's record").push(Received {
        line: line.trim_end().to_owned(),
        headers,
        body,
    });
    let mut stream = reader.into_inner();
    let (status, answer) = match stubbed {
        Stubbed::Answer(status, answer) => (*status, *answer),
        Stubbed::Cut => return,
        Stubbed::Held(release, status, answer) => {
            let _ = release
                .lock()
                .expect("the release")
                .recv_timeout(START_WITHIN);
            (*status, *answer)
        }
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} Stubbed\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{answer}",
        answer.len()
    );
    let _ = stream.flush();
}

/// A directory holding the secret file `name` with `contents` and a newline, and its path.
fn secret_file(directory: &Path, name: &str, contents: &str) -> String {
    let path = directory.join(name);
    std::fs::write(&path, format!("{contents}\n")).expect("the secret file is written");
    path.to_str().expect("a UTF-8 path").to_owned()
}

/// The exit code, stdout and stderr of `command`, which must end within `within`.
fn finished(command: Command, within: Duration) -> (Option<i32>, String, String) {
    match listening(command, within) {
        Ok(listening) => panic!("it listens at {}", listening.address),
        Err(ended) => ended,
    }
}

/// A launcher whose instances run `spec` on `environment` with `flags` added.
pub(super) fn artifact(spec: &str, environment: &str, flags: &[&str]) -> Artifact {
    let mut args = vec![
        "run".to_owned(),
        root().join(spec).display().to_string(),
        "--environment".to_owned(),
        root().join(environment).display().to_string(),
    ];
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    Artifact::HostBinary {
        path: PathBuf::from(env!("CARGO_BIN_EXE_b10x-spindle")),
        args,
    }
}

/// The plan of one `run --component` instance of `component`, its link listener at `listen`, its
/// peers at `peers`, and where `ingress` is given that ingress and the token as its settings.
pub(super) fn plan(
    artifact: Artifact,
    component: &str,
    listen: SocketAddr,
    peers: &[(&str, SocketAddr)],
    ingress: Option<SocketAddr>,
) -> LaunchPlan {
    LaunchPlan {
        instance_id: format!("{component}-0"),
        component: component.to_owned(),
        settings: ingress
            .map(|ingress| {
                vec![
                    ("ingress".to_owned(), ingress.to_string()),
                    ("ingress_token".to_owned(), TOKEN.to_owned()),
                ]
            })
            .unwrap_or_default(),
        artifact,
        request: Resources::default(),
        listen,
        peers: peers
            .iter()
            .map(|(peer, address)| Peer {
                component: (*peer).to_owned(),
                address: *address,
            })
            .collect(),
    }
}

/// A listener on `127.0.0.1` at a port the system chose, and its address.
pub(super) fn bound() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let address = listener.local_addr().expect("bound");
    (listener, address)
}

/// Launches `component` of the fixture as `run --component` with `flags`, its link listener and
/// ingress bound here and handed over; the ingress's address.
fn split_component(
    launcher: &mut ProcessLauncher,
    component: &str,
    flags: &[&str],
) -> (Box<dyn spindle_target::Running>, SocketAddr) {
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let plan = plan(
        artifact(SPLIT, SPLIT_ENVIRONMENT, flags),
        component,
        link_address,
        &[],
        Some(ingress_address),
    );
    launcher.hand(&plan.instance_id, link, Some(ingress));
    let running = launcher.launch(&plan).expect("the component starts");
    (running, ingress_address)
}

/// The epic's case (D1): rally served in one process on `laptop.toml`, and rally as three
/// `run --component` processes on `laptop-processes.toml` behind `run --front`, are sent the same
/// `OpenMatch` and [`TICKS`] `Tick` commands, the split run through the front. Each status is
/// equal, and so is the `MatchState` both answer after each command.
#[test]
fn the_front_reaches_the_accepting_component() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let (table_link, table_address) = bound();
    let (ingress, ingress_address) = bound();
    let (west_link, west) = bound();
    let (east_link, east) = bound();
    let rally = artifact(RALLY, PROCESSES, &[]);
    let table_plan = plan(
        rally.clone(),
        "rally-table",
        table_address,
        &[("rally-player-west", west), ("rally-player-east", east)],
        Some(ingress_address),
    );
    launcher.hand(&table_plan.instance_id, table_link, Some(ingress));
    let _table = launcher.launch(&table_plan).expect("the table starts");
    let mut players = Vec::new();
    for (player, address, link) in [
        ("rally-player-west", west, west_link),
        ("rally-player-east", east, east_link),
    ] {
        let player_plan = plan(
            rally.clone(),
            player,
            address,
            &[("rally-table", table_address)],
            None,
        );
        launcher.hand(&player_plan.instance_id, link, None);
        players.push(launcher.launch(&player_plan).expect("the player starts"));
    }
    let served = listening(
        spindle(&["run", RALLY, "--environment", LAPTOP], &[]),
        left(),
    )
    .unwrap_or_else(|ended| panic!("the served run ended: {ended:?}"));
    let fronted = front(
        RALLY,
        PROCESSES,
        &[],
        &[
            (
                "SPINDLE_INGRESS_OF_RALLY_TABLE",
                ingress_address.to_string(),
            ),
            ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
        ],
        left(),
    );

    let open = json!({"match_id": "m1", "target_score": 2});
    let tick = json!({"match_id": "m1"});
    let commands = std::iter::once(("rally.table.OpenMatch", open))
        .chain(std::iter::repeat_n(("rally.table.Tick", tick), TICKS));
    let (state_method, state_path) = route(
        RALLY,
        "rally-table",
        "rally.table.MatchState",
        &json!({"match_id": "m1"}),
    );
    for (index, (command, input)) in commands.enumerate() {
        let (method, path) = route(RALLY, "rally-table", command, &input);
        let body = input.to_string();
        let headers = [("Content-Type", "application/json")];
        let one = request(
            served.address,
            (&method, &path),
            &headers,
            Some(&body),
            left(),
        );
        let split = request(
            fronted.address,
            (&method, &path),
            &headers,
            Some(&body),
            left(),
        );
        assert_eq!(
            split.status, one.status,
            "command {index}, {command}: the front answered {split:?}, the one process {one:?}"
        );
        let one = request(
            served.address,
            (&state_method, &state_path),
            &[],
            None,
            left(),
        );
        let split = request(
            fronted.address,
            (&state_method, &state_path),
            &[],
            None,
            left(),
        );
        assert_eq!(one.status, 200, "the one process's MatchState: {one:?}");
        assert_eq!(
            split.json(),
            one.json(),
            "MatchState after command {index}, {command}"
        );
    }
}

/// The front answers the component's status and body bytes as they came, as `application/json`.
#[test]
fn the_front_relays_the_component_answer_byte_for_byte() {
    const BODY: &str = r#"{ "outcome" :"x",  "published":[] }"#;
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let ledger = Stub::start(Stubbed::Answer(201, BODY));
    let mut fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, ledger.address),
        START_WITHIN,
    );
    let answered = operation(
        fronted.address,
        LEDGER,
        MAKE,
        &json!({"entry_id": ENTRY, "note": "n"}),
        &[],
        START_WITHIN,
    );
    assert_eq!(answered.status, 201, "{answered:?}\n{}", fronted.stopped());
    assert_eq!(answered.body, BODY, "the body byte for byte");
    assert_eq!(
        answered.content_type.as_deref(),
        Some("application/json"),
        "{answered:?}"
    );
}

/// The forwarded request carries the method, path, query, `Content-Type` and body sent, the
/// component's own `Host` and the ingress token, and none of the client's other headers.
#[test]
fn the_front_forwards_no_client_header() {
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let ledger = Stub::start(Stubbed::Answer(201, r#"{"outcome":"made","published":[]}"#));
    let mut fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, ledger.address),
        START_WITHIN,
    );
    let (method, path) = route(SPLIT, LEDGER, MAKE, &json!({}));
    let target = format!("{path}?x=1&y=two");
    let body = json!({"entry_id": ENTRY, "note": "n"}).to_string();
    let caller = proof(MEMBER, &json!({"person_id": PERSON}));
    let answered = request(
        fronted.address,
        (&method, &target),
        &[
            ("Content-Type", "application/json"),
            ("Authorization", "Bearer other"),
            ("Spindle-Caller", caller.as_str()),
            ("Spindle-Proxy-Secret", "a-client-secret"),
            ("X-Client", "client-only"),
        ],
        Some(&body),
        START_WITHIN,
    );
    assert_eq!(answered.status, 201, "{answered:?}\n{}", fronted.stopped());
    let received = ledger.received();
    let [received] = received.as_slice() else {
        panic!("the ledger stub received one request: {received:?}");
    };
    assert_eq!(received.line, format!("{method} {target} HTTP/1.1"));
    assert_eq!(received.body, body.as_bytes(), "the body as sent");
    assert_eq!(received.all("content-type"), ["application/json"]);
    assert_eq!(
        received.all("host"),
        [format!("127.0.0.1:{}", ledger.address.port()).as_str()]
    );
    assert_eq!(
        received.all("authorization"),
        [format!("Bearer {TOKEN}").as_str()]
    );
    for header in ["spindle-caller", "spindle-proxy-secret", "x-client"] {
        assert!(
            received.all(header).is_empty(),
            "{header} is not forwarded: {received:?}"
        );
    }
    assert_eq!(desk.connections(), 0, "nothing reached desk");
}

/// A component nothing listens for answers `503` naming it and its address, `committed: false`.
#[test]
fn an_unreachable_component_answers_503() {
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let dead = dead_address();
    let mut fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, dead),
        START_WITHIN,
    );
    let answered = operation(
        fronted.address,
        LEDGER,
        MAKE,
        &json!({"entry_id": ENTRY, "note": "n"}),
        &[],
        START_WITHIN,
    );
    assert_eq!(answered.status, 503, "{answered:?}\n{}", fronted.stopped());
    let body = answered.json();
    let refused = body["refused"].as_str().unwrap_or_default();
    assert!(
        refused.contains(LEDGER) && refused.contains(&dead.to_string()),
        "the refusal names ledger and {dead}: {body}"
    );
    assert_eq!(body["committed"], json!(false), "{body}");
}

/// A component that read the request and closed without answering answers `502` naming it, with
/// `committed: "unknown"`, since the command may have run.
#[test]
fn an_answer_cut_off_after_the_request_answers_502_unknown() {
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let ledger = Stub::start(Stubbed::Cut);
    let mut fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, ledger.address),
        START_WITHIN,
    );
    let answered = operation(
        fronted.address,
        LEDGER,
        MAKE,
        &json!({"entry_id": ENTRY, "note": "n"}),
        &[],
        START_WITHIN,
    );
    assert_eq!(answered.status, 502, "{answered:?}\n{}", fronted.stopped());
    let body = answered.json();
    assert!(
        body["refused"]
            .as_str()
            .is_some_and(|refused| refused.contains(LEDGER)),
        "the refusal names ledger: {body}"
    );
    assert_eq!(body["committed"], json!("unknown"), "{body}");
    assert_eq!(ledger.received().len(), 1, "the request was written whole");
}

/// With ledger's address dead, a request routed to desk is answered as before.
#[test]
fn other_components_keep_answering() {
    const LISTED: &str = r#"{"rows":[]}"#;
    let desk = Stub::start(Stubbed::Answer(200, LISTED));
    let mut fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, dead_address()),
        START_WITHIN,
    );
    let refused = operation(
        fronted.address,
        LEDGER,
        MAKE,
        &json!({"entry_id": ENTRY, "note": "n"}),
        &[],
        START_WITHIN,
    );
    assert_eq!(refused.status, 503, "{refused:?}\n{}", fronted.stopped());
    let answered = operation(fronted.address, DESK, VISITS, &json!({}), &[], START_WITHIN);
    assert_eq!((answered.status, answered.body.as_str()), (200, LISTED));
}

/// While ledger holds a request, one routed to desk is answered; only then is ledger released, and
/// its answer arrives.
#[test]
fn a_slow_component_holds_no_other() {
    const LISTED: &str = r#"{"rows":[]}"#;
    const MADE: &str = r#"{"outcome":"made","published":[]}"#;
    let (release, released) = mpsc::channel();
    let desk = Stub::start(Stubbed::Answer(200, LISTED));
    let ledger = Stub::start(Stubbed::Held(Arc::new(Mutex::new(released)), 201, MADE));
    let fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, ledger.address),
        START_WITHIN,
    );
    let address = fronted.address;
    let held = std::thread::spawn(move || {
        operation(
            address,
            LEDGER,
            MAKE,
            &json!({"entry_id": ENTRY, "note": "n"}),
            &[],
            START_WITHIN,
        )
    });
    let deadline = Instant::now() + START_WITHIN;
    while ledger.received().is_empty() {
        assert!(
            Instant::now() < deadline,
            "ledger received no request within {START_WITHIN:?}"
        );
        std::thread::yield_now();
    }
    let answered = operation(fronted.address, DESK, VISITS, &json!({}), &[], START_WITHIN);
    assert_eq!(
        (answered.status, answered.body.as_str()),
        (200, LISTED),
        "desk answers while ledger holds its request"
    );
    release.send(()).expect("the ledger stub waits");
    let held = held.join().expect("the held request returns");
    assert_eq!((held.status, held.body.as_str()), (201, MADE));
}

/// story:front-ingress, D2: `front-split` as two `run --component` processes, each trusting
/// `Spindle-Caller` beside the front's secret, behind a front proving callers in `X-Caller`. A
/// `RecordVisit` sent to the front with the proof of `Member` and person P commits, and `VisitLog`
/// read through the front as `Auditor` lists one row whose `person_id` is P.
#[test]
fn the_front_forwards_the_proven_caller() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let client_secret = secret_file(dir.path(), "client", CLIENT_SECRET);
    let front_secret = secret_file(dir.path(), "front", FRONT_SECRET);
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let trusting = [
        "--trusted-caller-header",
        "Spindle-Caller",
        "--trusted-caller-secret",
        &front_secret,
    ];
    let (_desk, desk) = split_component(&mut launcher, DESK, &trusting);
    let (_ledger, ledger) = split_component(&mut launcher, LEDGER, &trusting);
    let fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[
            "--trusted-caller-header",
            "X-Caller",
            "--trusted-caller-secret",
            &client_secret,
            "--front-secret",
            &front_secret,
        ],
        &split_variables(desk, ledger),
        left(),
    );
    let member = proof(MEMBER, &json!({"person_id": PERSON}));
    let recorded = operation(
        fronted.address,
        DESK,
        RECORD,
        &json!({"visit_id": VISIT}),
        &[
            ("X-Caller", member.as_str()),
            ("Spindle-Proxy-Secret", CLIENT_SECRET),
        ],
        left(),
    );
    assert!(
        (200..300).contains(&recorded.status) && recorded.json()["outcome"] == json!("recorded"),
        "{recorded:?}"
    );
    let auditor = proof(AUDITOR, &json!({}));
    let log = operation(
        fronted.address,
        DESK,
        LOG,
        &json!({}),
        &[
            ("X-Caller", auditor.as_str()),
            ("Spindle-Proxy-Secret", CLIENT_SECRET),
        ],
        left(),
    );
    assert_eq!(log.status, 200, "{log:?}");
    let rows = log.json()["rows"].clone();
    assert_eq!(
        rows,
        json!([{"visit_id": VISIT, "person_id": PERSON}]),
        "{log:?}"
    );
}

/// D2: a front fixing its caller sends it to the component once in `Spindle-Caller`, beside the
/// secret of `--front-secret` in `Spindle-Proxy-Secret`.
#[test]
fn the_front_sends_the_fixed_caller() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let front_secret = secret_file(dir.path(), "front", FRONT_SECRET);
    let desk = Stub::start(Stubbed::Answer(
        201,
        r#"{"outcome":"recorded","published":[]}"#,
    ));
    let fixed = json!({"person_id": PERSON}).to_string();
    let mut fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[
            "--fixed-actor",
            MEMBER,
            "--fixed-caller",
            &fixed,
            "--front-secret",
            &front_secret,
        ],
        &split_variables(desk.address, dead_address()),
        START_WITHIN,
    );
    let answered = operation(
        fronted.address,
        DESK,
        RECORD,
        &json!({"visit_id": VISIT}),
        &[],
        START_WITHIN,
    );
    assert_eq!(answered.status, 201, "{answered:?}\n{}", fronted.stopped());
    let received = desk.received();
    let [received] = received.as_slice() else {
        panic!("desk received one request: {received:?}");
    };
    let callers = received.all("spindle-caller");
    let [caller] = callers.as_slice() else {
        panic!("Spindle-Caller is sent once: {received:?}");
    };
    let caller: Value = serde_json::from_str(caller).expect("the caller is JSON");
    assert_eq!(
        caller,
        json!({"actor": MEMBER, "caller": {"person_id": PERSON}})
    );
    assert_eq!(received.all("spindle-proxy-secret"), [FRONT_SECRET]);
}

/// The front proving callers, its client's secret file and the front's secret file.
fn proving_front(desk: SocketAddr, ledger: SocketAddr, dir: &Path) -> Listening {
    let client_secret = secret_file(dir, "client", CLIENT_SECRET);
    let front_secret = secret_file(dir, "front", FRONT_SECRET);
    front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[
            "--trusted-caller-header",
            "X-Caller",
            "--trusted-caller-secret",
            &client_secret,
            "--front-secret",
            &front_secret,
        ],
        &split_variables(desk, ledger),
        START_WITHIN,
    )
}

/// D3: with the front proving callers, a request without the proof answers `403` naming no actor,
/// and nothing reaches the component.
#[test]
fn an_unproven_request_is_refused_at_the_front() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let fronted = proving_front(desk.address, dead_address(), dir.path());
    let answered = operation(
        fronted.address,
        DESK,
        RECORD,
        &json!({"visit_id": VISIT}),
        &[("Spindle-Proxy-Secret", CLIENT_SECRET)],
        START_WITHIN,
    );
    assert_eq!(answered.status, 403, "{answered:?}");
    assert_eq!(
        answered.json(),
        json!({"refused": "not granted", "actor": null})
    );
    assert_eq!(desk.connections(), 0, "the stub received no connection");
}

/// D3: `RecordVisit` sent with the proof of `Auditor`, whose grant does not name it, answers `403`
/// naming `Auditor`, and nothing reaches the component.
#[test]
fn an_ungranted_caller_is_refused_at_the_front() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let fronted = proving_front(desk.address, dead_address(), dir.path());
    let auditor = proof(AUDITOR, &json!({}));
    let answered = operation(
        fronted.address,
        DESK,
        RECORD,
        &json!({"visit_id": VISIT}),
        &[
            ("X-Caller", auditor.as_str()),
            ("Spindle-Proxy-Secret", CLIENT_SECRET),
        ],
        START_WITHIN,
    );
    assert_eq!(answered.status, 403, "{answered:?}");
    assert_eq!(
        answered.json(),
        json!({"refused": "not granted", "actor": AUDITOR})
    );
    assert_eq!(desk.connections(), 0, "the stub received no connection");
}

/// D2: sent straight to desk's process with the ingress token, a `RecordVisit` carrying
/// `Spindle-Caller` and no front secret, or a wrong one, answers `403` naming no actor; without
/// the token it answers `401`. `VisitLog`, read through the front as `Auditor`, lists no row.
#[test]
fn a_component_refuses_a_caller_sent_around_the_front() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let front_secret = secret_file(dir.path(), "component-front", FRONT_SECRET);
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let (_desk, desk) = split_component(
        &mut launcher,
        DESK,
        &[
            "--trusted-caller-header",
            "Spindle-Caller",
            "--trusted-caller-secret",
            &front_secret,
        ],
    );
    let member = proof(MEMBER, &json!({"person_id": PERSON}));
    let (method, path) = route(SPLIT, DESK, RECORD, &json!({}));
    let body = json!({"visit_id": VISIT}).to_string();
    let host = format!("127.0.0.1:{}", desk.port());
    let bearer = format!("Bearer {TOKEN}");
    let around = |headers: &[(&str, &str)]| {
        let mut stream = TcpStream::connect(desk).expect("desk takes a connection");
        stream.set_read_timeout(Some(left())).expect("a timeout");
        let extra: String = headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{extra}\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .expect("the request is written");
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
        let status: u16 = head
            .split(' ')
            .nth(1)
            .and_then(|status| status.parse().ok())
            .unwrap_or(0);
        (status, body.to_owned())
    };
    let not_proven = json!({"refused": "not granted", "actor": null});
    for (case, headers) in [
        (
            "no front secret",
            vec![
                ("Authorization", bearer.as_str()),
                ("Spindle-Caller", member.as_str()),
            ],
        ),
        (
            "a wrong front secret",
            vec![
                ("Authorization", bearer.as_str()),
                ("Spindle-Caller", member.as_str()),
                ("Spindle-Proxy-Secret", "not-the-front-secret"),
            ],
        ),
    ] {
        let (status, body) = around(&headers);
        assert_eq!(status, 403, "{case}: {body}");
        let body: Value = serde_json::from_str(&body).expect("a JSON refusal");
        assert_eq!(body, not_proven, "{case}");
    }
    let (status, body) = around(&[
        ("Spindle-Caller", member.as_str()),
        ("Spindle-Proxy-Secret", FRONT_SECRET),
    ]);
    assert_eq!(status, 401, "without the ingress token: {body}");

    let fronted = proving_front(desk, dead_address(), dir.path());
    let auditor = proof(AUDITOR, &json!({}));
    let log = operation(
        fronted.address,
        DESK,
        LOG,
        &json!({}),
        &[
            ("X-Caller", auditor.as_str()),
            ("Spindle-Proxy-Secret", CLIENT_SECRET),
        ],
        left(),
    );
    assert_eq!(log.status, 200, "{log:?}");
    assert_eq!(log.json()["rows"], json!([]), "no visit was recorded");
}

/// D1: a front given only desk's ingress exits 1 before listening, naming ledger and its variable.
#[test]
fn a_missing_component_address_is_named() {
    let (code, stdout, stderr) = finished(
        spindle(
            &["run", SPLIT, "--environment", SPLIT_ENVIRONMENT, "--front"],
            &[
                ("SPINDLE_INGRESS_OF_DESK", dead_address().to_string()),
                ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
            ],
        ),
        START_WITHIN,
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    for named in [LEDGER, "SPINDLE_INGRESS_OF_LEDGER"] {
        assert!(stderr.contains(named), "names {named}: {stderr}");
    }
    assert!(!stdout.contains("listening"), "{stdout}");
}

/// D1: with both addresses and no token the front exits 1 before listening, naming its variable.
#[test]
fn a_front_without_the_ingress_token_is_named() {
    let (code, stdout, stderr) = finished(
        spindle(
            &["run", SPLIT, "--environment", SPLIT_ENVIRONMENT, "--front"],
            &[
                ("SPINDLE_INGRESS_OF_DESK", dead_address().to_string()),
                ("SPINDLE_INGRESS_OF_LEDGER", dead_address().to_string()),
            ],
        ),
        START_WITHIN,
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    assert!(
        stderr.contains("SPINDLE_SETTING_INGRESS_TOKEN"),
        "names the variable: {stderr}"
    );
    assert!(!stdout.contains("listening"), "{stdout}");
}

/// D2: a caller source without `--front-secret` exits 1 naming it, and so does `--front-secret`
/// without a caller source.
#[test]
fn a_caller_source_without_the_front_secret_exits_1() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let client_secret = secret_file(dir.path(), "client", CLIENT_SECRET);
    let front_secret = secret_file(dir.path(), "front", FRONT_SECRET);
    let variables = split_variables(dead_address(), dead_address());
    let deadline = Instant::now() + START_WITHIN;
    for flags in [
        vec![
            "--trusted-caller-header",
            "X-Caller",
            "--trusted-caller-secret",
            &client_secret,
        ],
        vec!["--front-secret", &front_secret],
    ] {
        let mut arguments = vec!["run", SPLIT, "--environment", SPLIT_ENVIRONMENT, "--front"];
        arguments.extend_from_slice(&flags);
        let (code, stdout, stderr) = finished(
            spindle(&arguments, &variables),
            deadline.saturating_duration_since(Instant::now()),
        );
        assert_eq!(
            code,
            Some(1),
            "{flags:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(
            stderr.contains("--front-secret"),
            "{flags:?}: names --front-secret: {stderr}"
        );
    }
}

/// D8: every flag that needs a host in this process, given with `--front`, exits 2, its error
/// line naming the flag and `--front`.
const REFUSED_WITH_FRONT: &[&[&str]] = &[
    &["--component", "desk"],
    &["--state", "state"],
    &["--scenario", "scenario.yaml"],
    &["--stdin"],
    &["--seed", "seed.json"],
    &["--decisions", "decisions.toml"],
    &["--answer-default"],
    &["--clock", "2026-02-01T00:00:00Z"],
    &["--mint-seed", "1"],
    &["--drop-retries"],
    &["--http", "binding.yaml"],
    &["--observe"],
    &["--observe-requests", "5", "--observe"],
    &["--observe-series", "aggregated", "--observe"],
];

#[test]
fn a_host_flag_with_front_is_refused() {
    let deadline = Instant::now() + START_WITHIN;
    for flag in REFUSED_WITH_FRONT.iter().copied() {
        let mut arguments = vec!["run", SPLIT, "--environment", SPLIT_ENVIRONMENT, "--front"];
        arguments.extend_from_slice(flag);
        let (code, stdout, stderr) = finished(
            spindle(&arguments, &[]),
            deadline.saturating_duration_since(Instant::now()),
        );
        assert_eq!(
            code,
            Some(2),
            "{flag:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
        // The error, from its first line to the usage line: clap lists several conflicting
        // flags one per line.
        let line = stderr
            .split_once("error:")
            .map(|(_, error)| error.split("Usage:").next().unwrap_or(error))
            .unwrap_or_else(|| panic!("{flag:?}: an error line: {stderr}"));
        assert!(
            line.contains("cannot be used with")
                && line.contains("--front")
                && flag
                    .iter()
                    .any(|word| word.starts_with("--") && line.contains(word)),
            "{flag:?}: the error line names the conflict of the flag and --front: {line}"
        );
        assert!(stdout.is_empty(), "{flag:?}: nothing ran: {stdout}");
    }
}

/// D4: the front answers `GET /api/model` as a served run of the fixture does, and
/// `GET /api/served` with a row per command and view of both components, each `served` and
/// `reason` as the front's caller source makes it.
#[test]
fn the_front_answers_the_model_and_served_routes() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let ledger = Stub::start(Stubbed::Answer(200, "{}"));
    let served = listening(
        spindle(&["run", SPLIT, "--environment", SPLIT_ENVIRONMENT], &[]),
        START_WITHIN,
    )
    .unwrap_or_else(|ended| panic!("the served run ended: {ended:?}"));
    let plain = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, ledger.address),
        START_WITHIN,
    );
    let model = ("GET", "/api/model");
    let one = request(served.address, model, &[], None, START_WITHIN);
    let fronted = request(plain.address, model, &[], None, START_WITHIN);
    assert_eq!(one.status, 200, "{one:?}");
    assert_eq!(fronted.status, 200, "{fronted:?}");
    assert_eq!(fronted.json(), one.json(), "the model");

    let row = |answer: &Answered, name: &str| -> Value {
        answer.json()["operations"]
            .as_array()
            .expect("operations")
            .iter()
            .find(|row| row["name"] == json!(name))
            .unwrap_or_else(|| panic!("a row for {name}: {answer:?}"))
            .clone()
    };
    let served_rows = request(
        plain.address,
        ("GET", "/api/served"),
        &[],
        None,
        START_WITHIN,
    );
    assert_eq!(served_rows.status, 200, "{served_rows:?}");
    assert_eq!(
        served_rows.json()["operations"].as_array().map(Vec::len),
        Some(5),
        "one row per command and view of desk and ledger: {served_rows:?}"
    );
    let record = row(&served_rows, RECORD);
    assert_eq!(record["served"], json!(false), "{record}");
    assert_eq!(
        record["reason"],
        json!(
            "this ingress does not serve the caller attributes it reads (`person_id`), which no \
             HTTP caller proves here"
        )
    );
    let log = row(&served_rows, LOG);
    assert_eq!(log["served"], json!(true), "{log}");
    assert!(log.get("reason").is_none(), "{log}");

    let proving = proving_front(desk.address, ledger.address, dir.path());
    let proven_rows = request(
        proving.address,
        ("GET", "/api/served"),
        &[("Spindle-Proxy-Secret", CLIENT_SECRET)],
        None,
        START_WITHIN,
    );
    assert_eq!(proven_rows.status, 200, "{proven_rows:?}");
    for name in [RECORD, LOG] {
        let row = row(&proven_rows, name);
        assert_eq!(row["served"], json!(true), "{row}");
        assert!(row.get("reason").is_none(), "{row}");
    }
    assert_eq!(
        desk.connections() + ledger.connections(),
        0,
        "nothing forwarded"
    );
}

/// D4: every other console route answers `501` naming the route, and nothing is forwarded.
#[test]
fn other_console_routes_answer_501_at_the_front() {
    let desk = Stub::start(Stubbed::Answer(200, "{}"));
    let ledger = Stub::start(Stubbed::Answer(200, "{}"));
    let fronted = front(
        SPLIT,
        SPLIT_ENVIRONMENT,
        &[],
        &split_variables(desk.address, ledger.address),
        START_WITHIN,
    );
    for (method, path) in [
        ("GET", "/api/events"),
        ("GET", "/api/history"),
        ("POST", "/api/reset"),
        ("GET", "/api/dead-letters"),
        ("POST", "/api/dead-letters/replay"),
        ("GET", "/api/clock"),
        ("POST", "/api/clock"),
    ] {
        let answered = request(fronted.address, (method, path), &[], None, START_WITHIN);
        assert_eq!(answered.status, 501, "{method} {path}: {answered:?}");
        let body = answered.json();
        assert_eq!(
            body,
            json!({
                "refused": format!("{method} {path} is not served by the front of a split run"),
                "committed": false,
            }),
            "{method} {path}"
        );
    }
    assert_eq!(
        desk.connections() + ledger.connections(),
        0,
        "nothing forwarded"
    );
}
