//! `run --component` (`story:run-one-component`): one component of any specification in its own
//! process, its event bindings carried over TCP, started as the process launcher starts an
//! instance.
//!
//! Every process a case starts is held by a guard that stops it when dropped (the launcher's
//! instances, and [`Guard`]), so a failing assertion never leaves a child running; every wait has a
//! hard bound, and a case's waits together stay below the runner's kill.
//!
//! On Linux a case that lets a child bind its own link listener gives it an address on a loopback
//! host of the case's own (`127.53.45.<n>`, [`host_of`]) at a port it holds on `127.0.0.1` until
//! it ends ([`ports`]), as `processes.rs` does; elsewhere the port is picked and let go. Every
//! ingress is a listener the case binds and hands over, so none is picked and let go.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use clap::Parser;
use serde_json::{Value, json};
use spindle_target::{Artifact, Exit, LaunchPlan, Launcher, Peer, ProcessLauncher, Resources};
use spindle_telemetry::FrameReader;

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a process may take to listen, to link, to answer a request or to end refused.
const START_WITHIN: Duration = Duration::from_secs(30);
/// How long a case waits to see that a request is not answered yet.
const NOT_YET: Duration = Duration::from_millis(500);
/// How long a component takes to end once its peer has gone or it was told to stop.
const END_WITHIN: Duration = Duration::from_secs(10);
/// How long the case's launcher gives an instance it stops between `SIGTERM` and `SIGKILL`
/// ([`ProcessLauncher::with_grace`]).
const STOP_GRACE: Duration = Duration::from_secs(5);
/// How long the launcher waits, at most, for each instance still running when it is dropped, as
/// on a failed assertion (`spindle-target`'s own bound).
const DROP_GRACE: Duration = Duration::from_secs(1);
/// How long the link bound is where a case lets it run out.
const LINK_WITHIN: Duration = Duration::from_secs(1);
/// How many `Tick` commands the rally case sends after `OpenMatch`.
const TICKS: usize = 16;
const _: () = assert!(
    START_WITHIN.as_secs() + STOP_GRACE.as_secs() + END_WITHIN.as_secs() + 3 * DROP_GRACE.as_secs()
        < KILL.as_secs(),
    "rally_split_matches_one_process starts the one process, links and drives the match under one \
     deadline, stops the table within the launcher's grace, waits for both players under one \
     deadline, and drops three instances, below the runner's kill"
);
const _: () = assert!(
    NOT_YET.as_millis()
        + START_WITHIN.as_millis()
        + END_WITHIN.as_millis()
        + 2 * DROP_GRACE.as_millis()
        < KILL.as_millis(),
    "run_component_serves_on_the_inherited_listeners waits NOT_YET for the early request, \
     START_WITHIN for its answer and END_WITHIN for shelf's line; \
     a_request_held_when_the_link_bound_runs_out_is_answered waits END_WITHIN for the table to \
     end and START_WITHIN for the answer; each drops at most two instances, below the runner's kill"
);
const _: () = assert!(
    NOT_YET.as_millis()
        + STOP_GRACE.as_millis()
        + START_WITHIN.as_millis()
        + DROP_GRACE.as_millis()
        < KILL.as_millis(),
    "a_request_held_on_sigterm_while_linking_is_answered waits NOT_YET, stops pad within the \
     launcher's grace, waits START_WITHIN for the answer and drops one instance, below the \
     runner's kill"
);
const _: () = assert!(
    START_WITHIN.as_millis() + 2 * DROP_GRACE.as_millis() < KILL.as_millis(),
    "run_component_reads_not_ready_until_linked, a_second_specification_runs_split, \
     a_component_process_sends_its_queues_to_its_collector, \
     run_component_accepts_the_launcher_environment, a_missing_peer_is_named, \
     a_networked_component_without_an_ingress_is_named, a_served_flag_with_component_is_refused \
     and link_within_is_checked_only_with_component each wait under one deadline and drop at \
     most two instances, below the runner's kill"
);
/// How long after `OpenMatch` the table's first tick that ran must show (rally ticks every second).
const TICKED_WITHIN: Duration = Duration::from_secs(5);
const _: () = assert!(
    START_WITHIN.as_millis() + TICKED_WITHIN.as_millis() + 3 * DROP_GRACE.as_millis()
        < KILL.as_millis(),
    "run_component_ticks_rally starts three processes and has OpenMatch answered under one \
     deadline, waits TICKED_WITHIN for a tick and drops three instances, below the runner's kill"
);
const _: () = assert!(
    START_WITHIN.as_secs() + 2 * DROP_GRACE.as_secs() < KILL.as_secs(),
    "each_component_process_counts_only_its_commands, the_observe_listener_needs_the_token, \
     the_observe_listener_routes_no_operation and \
     a_component_without_an_ingress_counts_its_external_answers each start at most two processes \
     and send every request under one deadline, and drop at most two instances, below the \
     runner's kill"
);
const _: () = assert!(
    START_WITHIN.as_secs() + 3 * DROP_GRACE.as_secs() < KILL.as_secs(),
    "each_rally_process_answers_the_four_routes starts three processes, links them and sends 12 \
     requests under one deadline, and drops three instances, below the runner's kill"
);
/// How many `Tick` commands `the_split_counts_add_up` sends after `OpenMatch`.
const COUNTED_TICKS: usize = 4;
const _: () = assert!(
    START_WITHIN.as_secs() + 3 * DROP_GRACE.as_secs() < KILL.as_secs(),
    "the_split_counts_add_up starts four processes, links them, sends ten commands and scrapes \
     four times under one deadline, awaits no stop, drops three instances and kills the served \
     run at once, below the runner's kill"
);

const RALLY: &str = "examples/rally/ess";
const NOTES: &str = "crates/spindle-control/tests/fixtures/notes";
const CASCADE: &str = "crates/spindle-cli/tests/fixtures/adversary-served-cascade";
const RESTART: &str = "crates/spindle-cli/tests/fixtures/restart";
const LAPTOP: &str = "examples/environments/laptop.toml";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const TOKEN: &str = "run-component-ingress-token";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// `dir`, named relative to the crate, the working directory of the test and of every process it
/// starts, so a socket path in it fits `sun_path` however deep the tree lies.
fn relative_to_the_crate(dir: &Path) -> PathBuf {
    let inside = dir
        .canonicalize()
        .expect("the directory")
        .strip_prefix(root())
        .expect("the target directory is in the workspace")
        .to_path_buf();
    Path::new("../..").join(inside)
}

/// Every case of this file that lets a child bind a link listener at an address the case names,
/// in order: on Linux the `n`-th listens on `127.53.45.<n>`.
const CASES: [&str; 12] = [
    "rally_split_matches_one_process",
    "run_component_serves_on_the_inherited_listeners",
    "run_component_reads_not_ready_until_linked",
    "a_request_held_when_the_link_bound_runs_out_is_answered",
    "a_request_held_on_sigterm_while_linking_is_answered",
    "run_component_ticks_rally",
    "each_component_process_counts_only_its_commands",
    "the_observe_listener_needs_the_token",
    "the_observe_listener_routes_no_operation",
    "each_rally_process_answers_the_four_routes",
    "the_split_counts_add_up",
    "a_component_without_an_ingress_counts_its_external_answers",
];

/// The loopback host the processes of `case` listen on: its own on Linux, `127.0.0.1` elsewhere.
fn host_of(case: &str) -> Ipv4Addr {
    let place = CASES
        .iter()
        .position(|listed| *listed == case)
        .unwrap_or_else(|| panic!("{case} is not in CASES"));
    if cfg!(target_os = "linux") {
        Ipv4Addr::new(
            127,
            53,
            45,
            u8::try_from(place + 1).expect("fewer than 255 cases"),
        )
    } else {
        Ipv4Addr::LOCALHOST
    }
}

/// The addresses one case hands its processes, each on the case's own host, at a port held on
/// `127.0.0.1` for as long as this lives where that host is not `127.0.0.1` itself.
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

/// A listener on `127.0.0.1` at a port the system chose, and its address.
fn bound() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let address = listener.local_addr().expect("bound");
    (listener, address)
}

/// `run <spec> --environment laptop-processes.toml`, the command line `deploy` gives an instance,
/// with `flags` added.
fn artifact<S: AsRef<str>>(spec: &str, flags: &[S]) -> Artifact {
    let mut args = vec![
        "run".to_owned(),
        root().join(spec).display().to_string(),
        "--environment".to_owned(),
        root().join(PROCESSES).display().to_string(),
    ];
    args.extend(flags.iter().map(|flag| flag.as_ref().to_owned()));
    Artifact::HostBinary {
        path: PathBuf::from(env!("CARGO_BIN_EXE_b10x-spindle")),
        args,
    }
}

fn plan(
    spec: &str,
    component: &str,
    listen: SocketAddr,
    peers: &[(&str, SocketAddr)],
) -> LaunchPlan {
    LaunchPlan {
        instance_id: format!("{component}-0"),
        component: component.to_owned(),
        settings: Vec::new(),
        artifact: artifact::<&str>(spec, &[]),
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

/// The settings `deploy` gives an instance reached over the network: its ingress and the token.
fn ingress_settings(ingress: SocketAddr) -> Vec<(String, String)> {
    vec![
        ("ingress".to_owned(), ingress.to_string()),
        ("ingress_token".to_owned(), TOKEN.to_owned()),
    ]
}

fn console(instance: &dyn spindle_target::Running) -> String {
    std::fs::read_to_string(instance.console()).unwrap_or_default()
}

/// Waits at most `within` for `instance` to end; the guard stops it if the test gives up.
fn ended(instance: &mut dyn spindle_target::Running, within: Duration) -> Exit {
    match instance.wait(within).expect("the instance is observable") {
        Some(exit) => exit,
        None => panic!(
            "{} did not end within {within:?}; console:\n{}",
            instance.instance_id(),
            console(instance)
        ),
    }
}

/// The method and path of `operation`'s route on `component`'s ingress, each path variable
/// filled from `input`.
fn route(spec: &str, component: &str, operation: &str, input: &Value) -> (String, String) {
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

/// Writes `method path` with `body` and the token on `stream`, a connection to an ingress.
fn send(stream: &mut TcpStream, method: &str, path: &str, body: Option<&Value>) {
    let port = stream.peer_addr().expect("connected").port();
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Connection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
}

/// The status and body `stream` answers before it closes, waiting at most `within` for each read.
fn answer(mut stream: TcpStream, within: Duration) -> (u16, String) {
    stream
        .set_read_timeout(Some(within))
        .expect("a read timeout");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    (status, body.to_owned())
}

/// One request to the ingress at `address`, answered within `within`.
fn call(
    address: SocketAddr,
    (method, path): &(String, String),
    body: Option<&Value>,
    within: Duration,
) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("the ingress takes a connection");
    send(&mut stream, method, path, body);
    answer(stream, within)
}

/// A child process killed and reaped when dropped.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `b10x-spindle` with `arguments`, run from the workspace with no `SPINDLE_` variable but
/// `variables`.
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

/// The exit code, stdout and stderr of `command`, which must end within `within`.
fn finished(mut command: Command, within: Duration) -> (Option<i32>, String, String) {
    let mut child = Guard(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts"),
    );
    let mut stdout = child.0.stdout.take().expect("stdout is piped");
    let mut stderr = child.0.stderr.take().expect("stderr is piped");
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + within;
    let status = loop {
        if let Some(status) = child.0.try_wait().expect("the child is observable") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "b10x-spindle {:?} did not end within {within:?}",
            command.get_args().collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = out.join().expect("stdout is read");
    let stderr = err.join().expect("stderr is read");
    (status.code(), stdout, stderr)
}

/// The served `run` of rally on `laptop.toml` with `flags`, every component in one process, and
/// the address it prints once listening, which must come within `within`.
fn served_rally(within: Duration, flags: &[&str]) -> (Guard, SocketAddr) {
    let mut arguments = vec!["run", RALLY, "--environment", LAPTOP];
    arguments.extend_from_slice(flags);
    let mut child = Guard(
        spindle(&arguments, &[])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("b10x-spindle starts"),
    );
    let stdout = child.0.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver
        .recv_timeout(within)
        .unwrap_or_else(|error| panic!("the served run printed no line: {error}"));
    let ready: Value =
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?} is not JSON: {error}"));
    let address = ready["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("the served run names no address: {ready}"));
    (child, address)
}

/// story:run-one-component, acceptance 1: rally served in one process, and rally as three
/// `run --component` processes, the table's ingress and link listener handed over and the players
/// binding theirs, are sent the same `OpenMatch` and the same `Tick` commands through the table's
/// ingress; the `MatchState` both answer is equal after each. No periodic binding fires in either
/// (D1), so only the commands move the ball. Then the table is stopped with SIGTERM and exits 143,
/// and each player exits 1 naming the table (D7). The one process's start, the links and the
/// match share one deadline, and the players' ends another.
#[test]
fn rally_split_matches_one_process() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("rally_split_matches_one_process", 2);
    let [west, east] = ports.addresses[..] else {
        panic!("two addresses");
    };
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let mut table_plan = plan(
        RALLY,
        "rally-table",
        link_address,
        &[("rally-player-west", west), ("rally-player-east", east)],
    );
    table_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&table_plan.instance_id, link, Some(ingress));
    let mut table = launcher.launch(&table_plan).expect("the table starts");
    let mut players = [("rally-player-west", west), ("rally-player-east", east)]
        .into_iter()
        .map(|(player, address)| {
            launcher
                .launch(&plan(
                    RALLY,
                    player,
                    address,
                    &[("rally-table", link_address)],
                ))
                .expect("the player starts")
        })
        .collect::<Vec<_>>();
    let (_served, served) = served_rally(left(), &[]);

    let open = json!({"match_id": "m1", "target_score": 2});
    let tick = json!({"match_id": "m1"});
    let commands = std::iter::once(("rally.table.OpenMatch", open))
        .chain(std::iter::repeat_n(("rally.table.Tick", tick), TICKS));
    let state = route(
        RALLY,
        "rally-table",
        "rally.table.MatchState",
        &json!({"match_id": "m1"}),
    );
    for (index, (command, input)) in commands.enumerate() {
        let sent = route(RALLY, "rally-table", command, &input);
        let one = call(served, &sent, Some(&input), left());
        let split = call(ingress_address, &sent, Some(&input), left());
        assert_eq!(
            split.0,
            one.0,
            "command {index}, {command}: the split run answered {split:?}, the one process \
             {one:?}; table:\n{}",
            console(table.as_ref())
        );
        let one = call(served, &state, None, left());
        let split = call(ingress_address, &state, None, left());
        assert_eq!(one.0, 200, "the one process's MatchState: {one:?}");
        let one: Value = serde_json::from_str(&one.1).expect("a MatchState");
        let split: Value = serde_json::from_str(&split.1).unwrap_or_else(|error| {
            panic!(
                "the split MatchState after command {index} is not JSON ({error}): {split:?}; \
                 table:\n{}",
                console(table.as_ref())
            )
        });
        assert_eq!(split, one, "MatchState after command {index}, {command}");
    }

    let exit = table.stop().expect("the table stops");
    assert_eq!(
        exit.code,
        Some(143),
        "SIGTERM ends the table with 143: {exit:?}\n{}",
        console(table.as_ref())
    );
    let end = Instant::now() + END_WITHIN;
    for player in &mut players {
        let exit = ended(
            player.as_mut(),
            end.saturating_duration_since(Instant::now()),
        );
        let text = console(player.as_ref());
        assert_eq!(exit.code, Some(1), "{exit:?}:\n{text}");
        assert!(
            text.contains("the link to rally-table"),
            "{} names the table whose link closed:\n{text}",
            player.instance_id()
        );
    }
}

/// The `MatchState` row of `body`, a view's answer: the row itself, or the first of its `rows`.
fn match_state(body: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(body).ok()?;
    let row = answer
        .get("rows")
        .and_then(|rows| rows.get(0))
        .unwrap_or(&answer);
    row.get("state")?.as_str().map(str::to_owned)
}

/// story:periodic-bindings-in-run, `run_component_ticks_rally` (D1, D3, D4, D6): rally as three
/// `run --component` processes, the setting `host_context_match_id` given to the table only. Sent
/// one `OpenMatch` and no `Tick` at the table's ingress, the table prints a line with
/// `"cause":"tick"` (a tick that ran: one before the match opened is refused `no-such-match` and
/// goes to stderr as text) and `MatchState` moves off `Serving`, both within [`TICKED_WITHIN`].
#[test]
fn run_component_ticks_rally() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("run_component_ticks_rally", 2);
    let [west, east] = ports.addresses[..] else {
        panic!("two addresses");
    };
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let mut table_plan = plan(
        RALLY,
        "rally-table",
        link_address,
        &[("rally-player-west", west), ("rally-player-east", east)],
    );
    table_plan.settings = ingress_settings(ingress_address);
    table_plan
        .settings
        .push(("host_context_match_id".to_owned(), "m1".to_owned()));
    launcher.hand(&table_plan.instance_id, link, Some(ingress));
    let table = launcher.launch(&table_plan).expect("the table starts");
    let players = [("rally-player-west", west), ("rally-player-east", east)]
        .into_iter()
        .map(|(player, address)| {
            launcher
                .launch(&plan(
                    RALLY,
                    player,
                    address,
                    &[("rally-table", link_address)],
                ))
                .expect("the player starts")
        })
        .collect::<Vec<_>>();

    let open = json!({"match_id": "m1", "target_score": 2});
    let sent = route(RALLY, "rally-table", "rally.table.OpenMatch", &open);
    let opened = call(ingress_address, &sent, Some(&open), left());
    assert!(
        (200..300).contains(&opened.0),
        "OpenMatch answered {opened:?}; table:\n{}",
        console(table.as_ref())
    );
    let state = route(
        RALLY,
        "rally-table",
        "rally.table.MatchState",
        &json!({"match_id": "m1"}),
    );
    let ticked_by = Instant::now() + TICKED_WITHIN;
    let ran_a_tick = |text: &str| {
        text.lines().any(|line| {
            serde_json::from_str::<Value>(line)
                .is_ok_and(|line| line["cause"] == "tick" && line["ran"] == "rally.table.Tick")
        })
    };
    let (mut ticked, mut moved) = (false, false);
    loop {
        let left = ticked_by.saturating_duration_since(Instant::now());
        if (ticked && moved) || left.is_zero() {
            break;
        }
        ticked = ran_a_tick(&console(table.as_ref()));
        let answered = call(ingress_address, &state, None, left);
        moved =
            answered.0 == 200 && match_state(&answered.1).is_some_and(|state| state != "Serving");
        std::thread::sleep(Duration::from_millis(100).min(left));
    }
    let texts = std::iter::once(&table)
        .chain(&players)
        .map(|instance| {
            format!(
                "{}:\n{}",
                instance.instance_id(),
                console(instance.as_ref())
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        ticked,
        "the table printed no tick that ran within {TICKED_WITHIN:?} of OpenMatch:\n{texts}"
    );
    assert!(
        moved,
        "MatchState is still Serving {TICKED_WITHIN:?} after OpenMatch:\n{texts}"
    );
    for player in &players {
        let text = console(player.as_ref());
        assert!(
            !text.contains("periodic binding"),
            "{} hosts no periodic binding and names none:\n{text}",
            player.instance_id()
        );
    }
}

/// story:run-one-component, acceptance 2 (D5): the `notes` fixture as two `run --component`
/// processes. `pad` is sent one `WriteNote` on its ingress; `shelf`, which only the binding
/// `shelve-note` reaches, counts `ShelveNote` once in a telemetry frame it sends to the collector
/// the case binds (`SPINDLE_TELEMETRY`, with `SPINDLE_INSTANCE_ID`).
#[test]
fn a_second_specification_runs_split() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let socket = relative_to_the_crate(dir.path()).join("telemetry.sock");
    let collector = UnixListener::bind(&socket).expect("the collector listens");
    collector
        .set_nonblocking(true)
        .expect("a non-blocking collector");
    let (pad_link, pad_address) = bound();
    let (ingress, ingress_address) = bound();
    let (shelf_link, shelf_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"))
        .with_telemetry(&socket)
        .expect("the endpoint fits");
    let mut pad_plan = plan(NOTES, "pad", pad_address, &[("shelf", shelf_address)]);
    pad_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&pad_plan.instance_id, pad_link, Some(ingress));
    let pad = launcher.launch(&pad_plan).expect("the pad starts");
    let shelf_plan = plan(NOTES, "shelf", shelf_address, &[("pad", pad_address)]);
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");

    let deadline = Instant::now() + START_WITHIN;
    let input = json!({"note_id": "n1", "text": "split"});
    let write = route(NOTES, "pad", "notes.pad.WriteNote", &input);
    let written = call(
        ingress_address,
        &write,
        Some(&input),
        deadline.saturating_duration_since(Instant::now()),
    );
    assert!(
        (200..300).contains(&written.0),
        "WriteNote: {written:?}\npad:\n{}\nshelf:\n{}",
        console(pad.as_ref()),
        console(shelf.as_ref())
    );

    let counted = "command.notes.shelf.ShelveNote.shelved";
    let ir = spindle_spec::load(&root().join(NOTES))
        .expect("notes compiles")
        .ir;
    let catalogue = spindle_telemetry::catalogue(&ir, "shelf").expect("a component");
    assert!(
        catalogue
            .counters
            .iter()
            .any(|counter| counter.name == counted),
        "{counted} is a counter of shelf"
    );
    // Each process that connects to the collector is read on a thread of its own, every frame
    // handed here; the threads end with the case, their reads bounded.
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        while Instant::now() < deadline {
            match collector.accept() {
                Ok((stream, _)) => {
                    let sender = sender.clone();
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(START_WITHIN));
                    std::thread::spawn(move || {
                        let mut frames = FrameReader::new(BufReader::new(stream));
                        while let Ok(Some(frame)) = frames.next_frame() {
                            if sender.send(frame).is_err() {
                                return;
                            }
                        }
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });
    let shelved = loop {
        let frame = receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|error| {
                panic!(
                    "no frame of shelf counted {counted} 1 ({error}):\nshelf:\n{}",
                    console(shelf.as_ref())
                )
            });
        if frame.instance_id != "shelf-0" {
            continue;
        }
        if let Some(counter) = frame
            .counters
            .iter()
            .find(|counter| counter.name == counted && counter.value > 0)
        {
            break counter.value;
        }
    };
    assert_eq!(shelved, 1, "shelf counted {counted}");
}

/// story:deployed-queue-gauges D1: `desk` and `archive` of the `restart` fixture launched as
/// `deploy` launches them, with a telemetry endpoint; their launcher says the collector reads
/// `queues`. With `archive` stopped (SIGSTOP), one `FileReport` sent to `desk` leaves the
/// `at_least_once` envelope of `keep-copy` sent and not acknowledged while the call waits on it,
/// and a frame of `desk` reads it: `keep-copy` at 1. An instance wired to no reading, or to an
/// empty one, never sends that frame.
#[test]
fn a_component_process_sends_its_queues_to_its_collector() {
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let socket = relative_to_the_crate(dir.path()).join("telemetry.sock");
    let collector = UnixListener::bind(&socket).expect("the collector listens");
    collector
        .set_nonblocking(true)
        .expect("a non-blocking collector");
    let (frames, received) = mpsc::channel();
    std::thread::spawn(move || {
        while Instant::now() < deadline {
            match collector.accept() {
                Ok((stream, _)) => {
                    let frames = frames.clone();
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(START_WITHIN));
                    std::thread::spawn(move || {
                        let mut reader = FrameReader::new(BufReader::new(stream));
                        while let Ok(Some(frame)) = reader.next_frame() {
                            if frames.send(frame).is_err() {
                                return;
                            }
                        }
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });

    let (archive_link, archive_address) = bound();
    let (desk_link, desk_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"))
        .with_telemetry(&socket)
        .expect("the endpoint fits");
    let archive_plan = plan(RESTART, "archive", archive_address, &[]);
    launcher.hand(&archive_plan.instance_id, archive_link, None);
    let archive = launcher.launch(&archive_plan).expect("the archive starts");
    let mut desk_plan = plan(
        RESTART,
        "desk",
        desk_address,
        &[("archive", archive_address)],
    );
    desk_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&desk_plan.instance_id, desk_link, Some(ingress));
    let desk = launcher.launch(&desk_plan).expect("the desk starts");
    let texts = || {
        format!(
            "desk:\n{}\narchive:\n{}",
            console(desk.as_ref()),
            console(archive.as_ref())
        )
    };

    let ready = ("GET".to_owned(), "/__spindle/ready".to_owned());
    while call(ingress_address, &ready, None, left()).0 != 200 {
        assert!(!left().is_zero(), "desk never read ready:\n{}", texts());
        std::thread::sleep(Duration::from_millis(20));
    }
    let group = archive
        .process_group()
        .and_then(|group| rustix::process::Pid::from_raw(i32::try_from(group).ok()?))
        .expect("the archive runs in a process group of its own");
    rustix::process::kill_process_group(group, rustix::process::Signal::STOP)
        .expect("the archive is stopped");
    let input = json!({"report_id": "r-1", "title": "quarterly"});
    let file = route(RESTART, "desk", "restart.desk.FileReport", &input);
    let mut unanswered =
        TcpStream::connect(ingress_address).expect("the ingress takes a connection");
    send(&mut unanswered, &file.0, &file.1, Some(&input));

    let waiting = spindle_telemetry::BindingGauge {
        binding: "keep-copy".to_owned(),
        value: 1,
    };
    let mut last = None;
    let read = loop {
        let Ok(frame) = received.recv_timeout(left()) else {
            break None;
        };
        if frame.instance_id != "desk-0" {
            continue;
        }
        let queues = frame.queues.clone();
        if queues
            .as_ref()
            .is_some_and(|queues| queues.unacknowledged.contains(&waiting))
        {
            break queues;
        }
        last = Some(frame);
    };
    let _ = rustix::process::kill_process_group(group, rustix::process::Signal::CONT);
    assert!(
        read.is_some(),
        "no frame of desk read {waiting:?} unacknowledged; its last: {last:?}\n{}",
        texts()
    );
}

/// story:run-one-component, acceptance 3 (D4): `pad` started with its link listener and its
/// ingress handed over (`SPINDLE_LISTEN_FD`, `SPINDLE_INGRESS_FD`). A `WriteNote` sent to the
/// handed ingress before `shelf` runs is not answered while `shelf` is missing; once `shelf`
/// starts, on a link listener the case binds and hands it, the command is answered on the handed
/// ingress. The case lets its own copies go with the handover, so only the children serve those
/// addresses, and a child that bound one itself would fail on the copy it inherited.
#[test]
fn run_component_serves_on_the_inherited_listeners() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("run_component_serves_on_the_inherited_listeners", 1);
    let shelf_address = ports.addresses[0];
    let (pad_link, pad_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut pad_plan = plan(NOTES, "pad", pad_address, &[("shelf", shelf_address)]);
    pad_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&pad_plan.instance_id, pad_link, Some(ingress));
    let mut pad = launcher.launch(&pad_plan).expect("the pad starts");

    let input = json!({"note_id": "early", "text": "before the shelf"});
    let write = route(NOTES, "pad", "notes.pad.WriteNote", &input);
    let mut early = TcpStream::connect(ingress_address).expect("the ingress takes a connection");
    send(&mut early, &write.0, &write.1, Some(&input));
    early
        .set_read_timeout(Some(NOT_YET))
        .expect("a read timeout");
    let mut byte = [0_u8; 1];
    let read = early.read(&mut byte);
    assert!(
        matches!(&read, Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)),
        "the command was answered, or its connection closed, before shelf linked: {read:?}\n{}",
        console(pad.as_ref())
    );
    assert!(
        pad.wait(Duration::ZERO).expect("observable").is_none(),
        "the pad waits for shelf:\n{}",
        console(pad.as_ref())
    );

    let shelf_link = TcpListener::bind(shelf_address).expect("the shelf's link listener binds");
    let shelf_plan = plan(NOTES, "shelf", shelf_address, &[]);
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");
    let (status, body) = answer(early, START_WITHIN);
    assert!(
        (200..300).contains(&status),
        "the command sent before shelf linked answered {status} {body:?} once it did:\npad:\n{}\n\
         shelf:\n{}",
        console(pad.as_ref()),
        console(shelf.as_ref())
    );
    let ran = |text: &str, command: &str| {
        text.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .any(|line| line.get("ran") == Some(&json!(command)))
    };
    let deadline = Instant::now() + END_WITHIN;
    while !ran(&console(shelf.as_ref()), "notes.shelf.ShelveNote") {
        assert!(
            Instant::now() < deadline,
            "shelf printed no ShelveNote it ran:\n{}",
            console(shelf.as_ref())
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let listening = format!("\"listening\":\"{pad_address}\"");
    assert!(
        console(pad.as_ref()).contains(&listening),
        "the pad listens on the handed link listener, {listening}:\n{}",
        console(pad.as_ref())
    );
}

/// The readiness a component's ingress answers while it waits for its links.
fn linking() -> Value {
    json!({"ready": false, "seed": "none", "stopping": false, "linking": true})
}

/// story:run-one-component: while `pad` waits for `shelf`, its ingress answers
/// `GET /__spindle/ready` `503` with `linking: true`, as a served run reads not ready before it is;
/// once `shelf` runs and the link is up, `200`. The probe is sent as soon as the ingress is handed
/// over, so it is the first request `pad` reads.
#[test]
fn run_component_reads_not_ready_until_linked() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("run_component_reads_not_ready_until_linked", 1);
    let shelf_address = ports.addresses[0];
    let (pad_link, pad_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut pad_plan = plan(NOTES, "pad", pad_address, &[("shelf", shelf_address)]);
    pad_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&pad_plan.instance_id, pad_link, Some(ingress));
    let pad = launcher.launch(&pad_plan).expect("the pad starts");

    let deadline = Instant::now() + START_WITHIN;
    let ready = ("GET".to_owned(), "/__spindle/ready".to_owned());
    let probe = || {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(
            !left.is_zero(),
            "pad never read ready:\n{}",
            console(pad.as_ref())
        );
        let (status, body) = call(ingress_address, &ready, None, left);
        let body: Value = serde_json::from_str(&body).unwrap_or_else(|error| {
            panic!(
                "the readiness is not JSON ({error}): {status} {body:?}\n{}",
                console(pad.as_ref())
            )
        });
        (status, body)
    };
    let (status, body) = probe();
    assert_eq!(
        (status, &body),
        (503, &linking()),
        "pad reads not ready while shelf is missing:\n{}",
        console(pad.as_ref())
    );

    let shelf_link = TcpListener::bind(shelf_address).expect("the shelf's link listener binds");
    let shelf_plan = plan(NOTES, "shelf", shelf_address, &[]);
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");
    loop {
        let (status, body) = probe();
        if status == 200 {
            assert_eq!(
                body,
                json!({"ready": true, "seed": "none", "stopping": false}),
                "linked"
            );
            break;
        }
        assert_eq!(
            (status, &body),
            (503, &linking()),
            "pad:\n{}\nshelf:\n{}",
            console(pad.as_ref()),
            console(shelf.as_ref())
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// story:run-one-component: a request the table holds while it waits for its players' links is
/// answered `503` when the link bound runs out, before the table exits 1 naming the players it
/// has no link from: it is not cut off with the process. The case listens at the players'
/// addresses itself, so the table reaches them and then waits for links that never come.
#[test]
fn a_request_held_when_the_link_bound_runs_out_is_answered() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("a_request_held_when_the_link_bound_runs_out_is_answered", 2);
    let [west, east] = ports.addresses[..] else {
        panic!("two addresses");
    };
    let _players =
        [west, east].map(|address| TcpListener::bind(address).expect("a player's address listens"));
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut table_plan = plan(
        RALLY,
        "rally-table",
        link_address,
        &[("rally-player-west", west), ("rally-player-east", east)],
    );
    table_plan.settings = ingress_settings(ingress_address);
    table_plan
        .settings
        .push(("link_within".to_owned(), LINK_WITHIN.as_secs().to_string()));
    launcher.hand(&table_plan.instance_id, link, Some(ingress));
    let mut table = launcher.launch(&table_plan).expect("the table starts");

    let open = json!({"match_id": "m1", "target_score": 2});
    let sent = route(RALLY, "rally-table", "rally.table.OpenMatch", &open);
    let mut held = TcpStream::connect(ingress_address).expect("the ingress takes a connection");
    send(&mut held, &sent.0, &sent.1, Some(&open));
    let exit = ended(table.as_mut(), END_WITHIN);
    let text = console(table.as_ref());
    assert_eq!(exit.code, Some(1), "{exit:?}:\n{text}");
    assert!(
        text.contains("has no link from") && text.contains("rally-player-west"),
        "the table names the players it has no link from:\n{text}"
    );
    let (status, body) = answer(held, START_WITHIN);
    assert_eq!(
        status, 503,
        "the request held while linking is answered, not cut off: {body:?}\n{text}"
    );
}

/// story:run-one-component (D7): a request `pad` holds while it retries `shelf`, which never
/// listens, is answered `503` when SIGTERM ends it with 143: it is not cut off with the process.
#[test]
fn a_request_held_on_sigterm_while_linking_is_answered() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("a_request_held_on_sigterm_while_linking_is_answered", 1);
    let (pad_link, pad_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let mut pad_plan = plan(NOTES, "pad", pad_address, &[("shelf", ports.addresses[0])]);
    pad_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&pad_plan.instance_id, pad_link, Some(ingress));
    let mut pad = launcher.launch(&pad_plan).expect("the pad starts");

    let input = json!({"note_id": "held", "text": "while linking"});
    let write = route(NOTES, "pad", "notes.pad.WriteNote", &input);
    let mut held = TcpStream::connect(ingress_address).expect("the ingress takes a connection");
    send(&mut held, &write.0, &write.1, Some(&input));
    held.set_read_timeout(Some(NOT_YET))
        .expect("a read timeout");
    let mut byte = [0_u8; 1];
    let read = held.peek(&mut byte);
    assert!(
        matches!(&read, Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)),
        "the command was answered, or its connection closed, while pad links: {read:?}\n{}",
        console(pad.as_ref())
    );
    let exit = pad.stop().expect("the pad stops");
    let text = console(pad.as_ref());
    assert_eq!(
        exit.code,
        Some(143),
        "SIGTERM ends pad with 143: {exit:?}\n{text}"
    );
    let (status, body) = answer(held, START_WITHIN);
    assert_eq!(
        status, 503,
        "the request held while linking is answered, not cut off: {body:?}\n{text}"
    );
}

/// story:run-one-component, acceptance 4: `pad`, whose `NoteWritten` leads to `shelf`, started
/// without `SPINDLE_PEER_SHELF` exits 1 naming the peer and the variable, before it listens.
#[test]
fn a_missing_peer_is_named() {
    let (_ingress, ingress_address) = bound();
    let (code, stdout, stderr) = finished(
        spindle(
            &["run", NOTES, "--environment", PROCESSES],
            &[
                ("SPINDLE_COMPONENT", "pad".to_owned()),
                ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
                ("SPINDLE_SETTING_INGRESS", ingress_address.to_string()),
                ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
            ],
        ),
        START_WITHIN,
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    for named in ["shelf", "SPINDLE_PEER_SHELF", "shelve-note"] {
        assert!(
            stderr.contains(named),
            "the refusal names {named}: {stderr}"
        );
    }
    assert!(
        !stdout.contains("listening"),
        "nothing listened or ran: {stdout}"
    );
}

/// story:run-one-component D2: `pad`, reached over the network, started with neither the setting
/// `ingress` nor an ingress handed over, exits 1 naming `SPINDLE_SETTING_INGRESS`, before it
/// listens.
#[test]
fn a_networked_component_without_an_ingress_is_named() {
    let (code, stdout, stderr) = finished(
        spindle(
            &["run", NOTES, "--environment", PROCESSES],
            &[
                ("SPINDLE_COMPONENT", "pad".to_owned()),
                ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
                ("SPINDLE_PEER_SHELF", "127.0.0.1:9".to_owned()),
            ],
        ),
        START_WITHIN,
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    for named in ["pad", "SPINDLE_SETTING_INGRESS"] {
        assert!(
            stderr.contains(named),
            "the refusal names {named}: {stderr}"
        );
    }
    assert!(
        !stdout.contains("listening"),
        "nothing listened or ran: {stdout}"
    );
}

/// Every flag of `run` that `--component` refuses, with a value it would take (D3, D6): those
/// only a served run reads, `--scenario`, and those whose work a component run does not do
/// (`--stdin`, `--drop-retries`, `--clock`, `--mint-seed`). `--decisions` and `--answer-default`
/// are taken: a component run answers its external causes as a served run does
/// (`story:run-component-answers-external-causes`); so is `--state`, which keeps the component's
/// state across runs (`story:committed-events-survive-restart`, `split_restart.rs`), and so are
/// `--trusted-caller-header` and `--trusted-caller-secret`, by which a component trusts the caller
/// a front sends it (`story:front-ingress`, D2, `front.rs`), and `--observe`, `--observe-requests`
/// and `--observe-series`, by which a component process answers the reserved routes
/// (`story:component-process-observe`, `component_observe.rs`).
const REFUSED_WITH_COMPONENT: &[&[&str]] = &[
    &["--port", "0"],
    &["--scenario", "scenario.yaml"],
    &["--http", "binding.yaml"],
    &["--address", "127.0.0.1"],
    &["--tls-cert", "cert.pem", "--tls-key", "key.pem"],
    &["--tls-key", "key.pem", "--tls-cert", "cert.pem"],
    &[
        "--tls-client-ca",
        "ca.pem",
        "--tls-cert",
        "c",
        "--tls-key",
        "k",
    ],
    &["--fixed-actor", "notes.Writer"],
    &["--fixed-caller", "{}", "--fixed-actor", "notes.Writer"],
    &["--caller-token", "token.toml"],
    &["--seed", "seed.json"],
    &["--drain", "1"],
    &["--max-connections", "4"],
    &["--max-head-bytes", "4096"],
    &["--request-timeout", "5"],
    &["--log-format", "json"],
    &["--stdin"],
    &["--drop-retries"],
    &["--clock", "2026-02-01T00:00:00Z"],
    &["--mint-seed", "1"],
    &["--log-format", "text"],
];

/// story:run-one-component, acceptance 5 (D3): `run --component` with `--port`, with
/// `--scenario` and with `--http` each exits 2 naming the conflict, `--component` given as a flag
/// or read from `SPINDLE_COMPONENT`; and every other flag of [`REFUSED_WITH_COMPONENT`] is refused
/// by the command line as a conflict with `--component`. `--state` left the list with
/// `story:committed-events-survive-restart`.
#[test]
fn a_served_flag_with_component_is_refused() {
    let deadline = Instant::now() + START_WITHIN;
    for flag in &REFUSED_WITH_COMPONENT[..3] {
        let mut flagged = vec![
            "run",
            NOTES,
            "--environment",
            PROCESSES,
            "--component",
            "pad",
        ];
        flagged.extend_from_slice(flag);
        let mut from_environment = vec!["run", NOTES, "--environment", PROCESSES];
        from_environment.extend_from_slice(flag);
        for (arguments, variables) in [
            (flagged, Vec::new()),
            (
                from_environment,
                vec![("SPINDLE_COMPONENT", "pad".to_owned())],
            ),
        ] {
            let (code, stdout, stderr) = finished(
                spindle(&arguments, &variables),
                deadline.saturating_duration_since(Instant::now()),
            );
            assert_eq!(
                code,
                Some(2),
                "{arguments:?} {variables:?}\nstdout: {stdout}\nstderr: {stderr}"
            );
            for named in ["--component", flag[0]] {
                assert!(
                    stderr.contains(named),
                    "{arguments:?}: stderr names {named}: {stderr}"
                );
            }
            assert!(stdout.is_empty(), "{arguments:?}: nothing ran: {stdout}");
        }
    }
    for flag in REFUSED_WITH_COMPONENT.iter().copied() {
        let mut arguments = vec!["b10x-spindle", "run", "spec", "--environment", "env.toml"];
        arguments.extend_from_slice(flag);
        spindle_cli::cli::Cli::try_parse_from(&arguments)
            .unwrap_or_else(|error| panic!("{flag:?} parses without --component: {error}"));
        arguments.extend(["--component", "pad"]);
        let error = spindle_cli::cli::Cli::try_parse_from(&arguments)
            .err()
            .unwrap_or_else(|| panic!("{flag:?} is taken with --component"));
        assert_eq!(
            error.kind(),
            clap::error::ErrorKind::ArgumentConflict,
            "{flag:?}: {error}"
        );
        let text = error.to_string();
        assert!(
            text.contains("--component")
                && flag
                    .iter()
                    .any(|word| word.starts_with("--") && text.contains(word)),
            "{flag:?}: the error names --component and the flag: {text}"
        );
    }
}

/// `--link-within`, "only with `--component`; ignored otherwise", for `run` and for `play`: a
/// value that is no bound (`0`, not a number) parses without `--component` and is refused with it,
/// naming `--link-within`; a bound of 1 s parses with it.
#[test]
fn link_within_is_checked_only_with_component() {
    for command in [
        ["run", NOTES, "--environment", PROCESSES],
        ["play", RALLY, "--environment", PROCESSES],
    ] {
        for bound in ["0", "soon"] {
            let mut arguments = vec!["b10x-spindle"];
            arguments.extend(command);
            arguments.extend(["--link-within", bound]);
            spindle_cli::cli::Cli::try_parse_from(&arguments).unwrap_or_else(|error| {
                panic!("{arguments:?} is ignored without --component: {error}")
            });
            arguments.extend(["--component", "pad"]);
            let error = spindle_cli::cli::Cli::try_parse_from(&arguments)
                .err()
                .unwrap_or_else(|| panic!("{arguments:?} is refused with --component"));
            assert_eq!(
                error.kind(),
                clap::error::ErrorKind::ValueValidation,
                "{arguments:?}: {error}"
            );
            assert!(
                error.to_string().contains("--link-within"),
                "{arguments:?}: {error}"
            );
        }
        let mut arguments = vec!["b10x-spindle"];
        arguments.extend(command);
        arguments.extend(["--link-within", "1", "--component", "pad"]);
        spindle_cli::cli::Cli::try_parse_from(&arguments)
            .unwrap_or_else(|error| panic!("{arguments:?} parses: {error}"));
    }
    let (code, stdout, stderr) = finished(
        spindle(
            &["run", NOTES, "--environment", PROCESSES],
            &[
                ("SPINDLE_COMPONENT", "pad".to_owned()),
                ("SPINDLE_SETTING_LINK_WITHIN", "0".to_owned()),
            ],
        ),
        START_WITHIN,
    );
    assert_eq!(code, Some(2), "stdout: {stdout}\nstderr: {stderr}");
    for named in ["--link-within", "SPINDLE_SETTING_LINK_WITHIN"] {
        assert!(
            stderr.contains(named),
            "the refusal names {named}: {stderr}"
        );
    }
}

/// `story:committed-events-survive-restart`: `run --help` says that a restart starts each
/// periodic binding anew and keeps no pending tick (ESS's `lifetime: host_instance`), and that
/// `--state` with `--component` keeps the component's state and replays its unacknowledged
/// `at_least_once` events.
#[test]
fn ticks_restart_as_a_new_activation() {
    let Err(help) = spindle_cli::cli::Cli::try_parse_from(["b10x-spindle", "run", "--help"]) else {
        panic!("--help answers the help");
    };
    let help = help
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for said in [
        "A restart starts each periodic binding anew and keeps no pending tick",
        "With `--state`, the component keeps its state",
        "replays each event its store committed whose `at_least_once` envelopes were not acknowledged",
    ] {
        assert!(help.contains(said), "run --help says {said:?}:\n{help}");
    }
}

/// story:run-one-component, acceptance 6 (D4): with every variable `deploy` sets for an instance in
/// its environment (`SPINDLE_INSTANCE_ID`, `SPINDLE_COMPONENT`, `SPINDLE_LISTEN`,
/// `SPINDLE_TELEMETRY`, `SPINDLE_PEER_<COMPONENT>`, `SPINDLE_LISTEN_FD`, `SPINDLE_INGRESS_FD`, the
/// settings `ingress` and `ingress_token`, and placement settings such as `link_within` and
/// `console`), `run` is not refused by the command line, links and answers.
#[test]
fn run_component_accepts_the_launcher_environment() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let socket = relative_to_the_crate(dir.path()).join("telemetry.sock");
    let _collector = UnixListener::bind(&socket).expect("the collector listens");
    let (pad_link, pad_address) = bound();
    let (ingress, ingress_address) = bound();
    let (shelf_link, shelf_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"))
        .with_telemetry(&socket)
        .expect("the endpoint fits");
    let placed = [
        ("link_within".to_owned(), "20".to_owned()),
        ("console".to_owned(), "off".to_owned()),
    ];
    let mut pad_plan = plan(NOTES, "pad", pad_address, &[("shelf", shelf_address)]);
    pad_plan.settings = ingress_settings(ingress_address);
    pad_plan.settings.extend(placed.iter().cloned());
    let variables = spindle_target::launch_variables(&pad_plan, None).expect("the variables");
    for variable in [
        "SPINDLE_INSTANCE_ID",
        "SPINDLE_COMPONENT",
        "SPINDLE_LISTEN",
        "SPINDLE_PEER_SHELF",
        "SPINDLE_SETTING_INGRESS",
        "SPINDLE_SETTING_INGRESS_TOKEN",
        "SPINDLE_SETTING_LINK_WITHIN",
        "SPINDLE_SETTING_CONSOLE",
    ] {
        assert!(
            variables.contains_key(variable),
            "the launcher sets {variable}"
        );
    }
    launcher.hand(&pad_plan.instance_id, pad_link, Some(ingress));
    let pad = launcher.launch(&pad_plan).expect("the pad starts");
    let mut shelf_plan = plan(NOTES, "shelf", shelf_address, &[("pad", pad_address)]);
    shelf_plan.settings = placed.to_vec();
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");

    let input = json!({"note_id": "n1", "text": "launched"});
    let write = route(NOTES, "pad", "notes.pad.WriteNote", &input);
    let (status, body) = call(ingress_address, &write, Some(&input), START_WITHIN);
    let texts = format!(
        "pad:\n{}\nshelf:\n{}",
        console(pad.as_ref()),
        console(shelf.as_ref())
    );
    assert!(
        (200..300).contains(&status),
        "WriteNote answered {status} {body:?}\n{texts}"
    );
    assert!(
        !texts.contains("cannot be used with"),
        "no variable was refused as a conflict:\n{texts}"
    );
    for (instance, address) in [("pad", pad_address), ("shelf", shelf_address)] {
        assert!(
            texts.contains(&format!("\"listening\":\"{address}\"")),
            "{instance} listens at {address}:\n{texts}"
        );
    }
}

/// `story:test-step-headroom` (D2): `run --component` reads how long a peer waits for what its
/// command led to elsewhere from the setting `settle_within` (`SPINDLE_SETTING_SETTLE_WITHIN`,
/// whole seconds, at least 1); without it the bound is the host's `SETTLE_WITHIN`, 10 s. Two
/// relay pairs run side by side (`adversary_w48_u1`), each `probe` asking a desk that holds its
/// answer [`HELD`]: the `front` with the setting at 1 fails its `Kick` within 3 s, the `front`
/// without it waits the answer out and answers it `2xx`. A setting that is not a whole number of
/// seconds, at least 1, stops the run naming its variable.
#[test]
fn a_component_reads_its_settle_bound_from_the_setting() {
    use super::adversary_w48_u1::{Desk, RELAY, TOKEN, document, kick, split_pair_with};
    /// How long each desk holds its first answer: past a settle bound of 1 s, well inside 10 s.
    const HELD: Duration = Duration::from_millis(1500);
    const VARIABLE: &str = "SPINDLE_SETTING_SETTLE_WITHIN";
    assert_eq!(spindle_host::SETTLE_WITHIN, Duration::from_secs(10));
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let short_desk = Desk::start(HELD, false);
    let default_desk = Desk::start(HELD, false);
    let short = document(&dir, "short.toml", "tcp", &short_desk.url(), 20_000);
    let default = document(&dir, "default.toml", "tcp", &default_desk.url(), 20_000);
    let pair = |environment: String, settings: &'static [(&'static str, &'static str)]| {
        std::thread::spawn(move || {
            let (front, probe, ingress) = split_pair_with(&environment, settings);
            let asked = Instant::now();
            let answered = kick(ingress, Some(TOKEN), "k1", START_WITHIN);
            (answered, asked.elapsed(), front, probe)
        })
    };
    let short = pair(short, &[(VARIABLE, "1")]);
    let default = pair(default, &[]);
    let refused = finished(
        spindle(
            &[
                "run",
                RELAY,
                "--environment",
                &document(&dir, "refused.toml", "tcp", &default_desk.url(), 1000),
            ],
            &[
                ("SPINDLE_COMPONENT", "front".to_owned()),
                ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
                ("SPINDLE_PEER_PROBE", "127.0.0.1:9".to_owned()),
                ("SPINDLE_SETTING_INGRESS", "127.0.0.1:9".to_owned()),
                ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
                (VARIABLE, "0".to_owned()),
            ],
        ),
        START_WITHIN,
    );
    let ((status, body), waited, front, _probe) = short.join().expect("the pair with the setting");
    assert_eq!(
        status,
        501,
        "with {VARIABLE}=1 front fails the request it waited on past 1 s ({waited:?}): {body}; \
         front:\n{}",
        front.err()
    );
    assert!(
        waited < Duration::from_secs(3),
        "with {VARIABLE}=1 the Kick is failed within 3 s, not {waited:?}"
    );
    let ((status, body), waited, front, _probe) =
        default.join().expect("the pair without the setting");
    assert!(
        (200..300).contains(&status),
        "without {VARIABLE} front waits out a call of {HELD:?} ({waited:?}): {status} {body}; \
         front:\n{}",
        front.err()
    );
    let (code, _, stderr) = refused;
    assert_eq!(code, Some(1), "{VARIABLE}=0: {stderr}");
    assert!(
        stderr.contains(VARIABLE) && stderr.contains("at least 1"),
        "{VARIABLE}=0 is refused naming it: {stderr}"
    );
}

/// The samples of `spindle_commands_total` in the scrape `body`, by command and outcome.
fn commands_total(body: &str) -> BTreeMap<(String, String), u64> {
    body.lines()
        .filter_map(|line| line.strip_prefix("spindle_commands_total{"))
        .map(|line| {
            let (labels, value) = line
                .split_once("} ")
                .unwrap_or_else(|| panic!("a sample: {line}"));
            let label = |name: &str| {
                labels
                    .split(',')
                    .find_map(|pair| pair.strip_prefix(&format!("{name}=\"")))
                    .and_then(|value| value.strip_suffix('"'))
                    .unwrap_or_else(|| panic!("{name} in {labels}"))
                    .to_owned()
            };
            (
                (label("command"), label("outcome")),
                value
                    .trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("a count: {line}")),
            )
        })
        .collect()
}

/// `GET path` at the guarded listener `address`, with the token and its own `Host`.
fn scraped(address: SocketAddr, path: &str, within: Duration) -> (u16, String) {
    call(address, &("GET".to_owned(), path.to_owned()), None, within)
}

/// One request written as given on its own connection to `address`: `method path` with
/// `Host: <host>`, and the token where `token`; the status and body answered within `within`.
fn guarded(
    address: SocketAddr,
    (method, path): (&str, &str),
    host: &str,
    token: bool,
    within: Duration,
) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("the listener takes a connection");
    let authorization = if token {
        format!("Authorization: Bearer {TOKEN}\r\n")
    } else {
        String::new()
    };
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{authorization}Connection: close\r\n\
         Content-Length: 0\r\n\r\n"
    )
    .expect("the request is written");
    answer(stream, within)
}

/// The settings of an instance with no ingress that observes on `--observe-listen`: the token.
fn token_setting() -> Vec<(String, String)> {
    vec![("ingress_token".to_owned(), TOKEN.to_owned())]
}

/// The flags of an instance observed on `--observe-listen` at `address`.
fn observed_at(address: SocketAddr) -> Vec<String> {
    vec![
        "--observe".to_owned(),
        "--observe-listen".to_owned(),
        address.to_string(),
    ]
}

/// story:component-process-observe: `notes` split, `pad` observed on its ingress and `shelf` on
/// `--observe-listen`, launched as `a_second_specification_runs_split` launches them, and sent one
/// `WriteNote`. Each process's `spindle_commands_total` holds exactly its own command, at 1.
#[test]
fn each_component_process_counts_only_its_commands() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("each_component_process_counts_only_its_commands", 1);
    let shelf_observed = ports.addresses[0];
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (pad_link, pad_address) = bound();
    let (ingress, ingress_address) = bound();
    let (shelf_link, shelf_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut pad_plan = plan(NOTES, "pad", pad_address, &[("shelf", shelf_address)]);
    pad_plan.artifact = artifact(NOTES, &["--observe"]);
    pad_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&pad_plan.instance_id, pad_link, Some(ingress));
    let pad = launcher.launch(&pad_plan).expect("the pad starts");
    let mut shelf_plan = plan(NOTES, "shelf", shelf_address, &[("pad", pad_address)]);
    shelf_plan.artifact = artifact(NOTES, &observed_at(shelf_observed));
    shelf_plan.settings = token_setting();
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");

    let input = json!({"note_id": "n1", "text": "observed"});
    let write = route(NOTES, "pad", "notes.pad.WriteNote", &input);
    let written = call(ingress_address, &write, Some(&input), left());
    let texts = || {
        format!(
            "pad:\n{}\nshelf:\n{}",
            console(pad.as_ref()),
            console(shelf.as_ref())
        )
    };
    assert!(
        (200..300).contains(&written.0),
        "WriteNote: {written:?}\n{}",
        texts()
    );
    for (address, command, outcome) in [
        (ingress_address, "notes.pad.WriteNote", "written"),
        (shelf_observed, "notes.shelf.ShelveNote", "shelved"),
    ] {
        let (status, body) = scraped(address, "/__spindle/metrics", left());
        assert_eq!(status, 200, "{body}\n{}", texts());
        assert_eq!(
            commands_total(&body),
            BTreeMap::from([((command.to_owned(), outcome.to_owned()), 1)]),
            "the process at {address} counts only {command}:\n{body}"
        );
    }
}

/// story:component-process-observe (D3): `shelf` alone, observed on `--observe-listen`, waits for
/// `pad`'s link; meanwhile its listener's guard answers: a scrape without the token `401`, and
/// one with the token and a foreign `Host` `403`.
#[test]
fn the_observe_listener_needs_the_token() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("the_observe_listener_needs_the_token", 1);
    let observed = ports.addresses[0];
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (shelf_link, shelf_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut shelf_plan = plan(NOTES, "shelf", shelf_address, &[]);
    shelf_plan.artifact = artifact(NOTES, &observed_at(observed));
    shelf_plan.settings = token_setting();
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");

    let own = format!("127.0.0.1:{}", observed.port());
    let tokenless = loop {
        // The child binds the address itself: until it does, the case's connection is refused.
        match TcpStream::connect(observed) {
            Ok(stream) => {
                drop(stream);
                break guarded(observed, ("GET", "/__spindle/metrics"), &own, false, left());
            }
            Err(error) => {
                assert!(
                    !left().is_zero(),
                    "shelf never listened at {observed} ({error}):\n{}",
                    console(shelf.as_ref())
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };
    assert_eq!(
        tokenless.0,
        401,
        "{tokenless:?}\n{}",
        console(shelf.as_ref())
    );
    let foreign = format!("elsewhere.invalid:{}", observed.port());
    let elsewhere = guarded(
        observed,
        ("GET", "/__spindle/metrics"),
        &foreign,
        true,
        left(),
    );
    assert_eq!(elsewhere.0, 403, "{elsewhere:?}");
}

/// story:component-process-observe (D2): the `--observe-listen` listener routes no command and no
/// view: with the token, `ShelveNote`'s and `WriteNote`'s derived routes and `GET /api/model`
/// answer `404`, while `shelf` still waits for its link.
#[test]
fn the_observe_listener_routes_no_operation() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports("the_observe_listener_routes_no_operation", 1);
    let observed = ports.addresses[0];
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (shelf_link, shelf_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut shelf_plan = plan(NOTES, "shelf", shelf_address, &[]);
    shelf_plan.artifact = artifact(NOTES, &observed_at(observed));
    shelf_plan.settings = token_setting();
    launcher.hand(&shelf_plan.instance_id, shelf_link, None);
    let shelf = launcher.launch(&shelf_plan).expect("the shelf starts");

    while TcpStream::connect(observed).is_err() {
        assert!(
            !left().is_zero(),
            "shelf never listened at {observed}:\n{}",
            console(shelf.as_ref())
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let note = json!({"note_id": "n1", "text": "nowhere"});
    for (sent, body) in [
        (
            route(NOTES, "shelf", "notes.shelf.ShelveNote", &note),
            Some(&note),
        ),
        (
            route(NOTES, "pad", "notes.pad.WriteNote", &note),
            Some(&note),
        ),
        (("GET".to_owned(), "/api/model".to_owned()), None),
    ] {
        let (status, answered) = call(observed, &sent, body, left());
        assert_eq!(
            status,
            404,
            "{sent:?} on the observe listener: {answered}\n{}",
            console(shelf.as_ref())
        );
    }
}

/// The `command` nodes of the topology `body`, sorted.
fn command_nodes(body: &str) -> Vec<String> {
    let topology: Value =
        serde_json::from_str(body).unwrap_or_else(|error| panic!("{error}: {body}"));
    assert_eq!(topology["format"], "spindle-topology/1", "{topology}");
    let mut commands = topology["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter(|node| node["kind"] == "command")
        .map(|node| node["name"].as_str().expect("a name").to_owned())
        .collect::<Vec<_>>();
    commands.sort();
    commands
}

/// Rally as three `run --component` processes, launched as `rally_split_matches_one_process`
/// launches them, the table observed on its ingress and each player on `--observe-listen` at an
/// address of `case`: the launcher, the instances and the address each is scraped at, the table
/// first.
fn observed_rally(
    case: &str,
    dir: &Path,
) -> (
    ProcessLauncher,
    Vec<Box<dyn spindle_target::Running>>,
    Vec<SocketAddr>,
    Ports,
) {
    let ports = ports(case, 4);
    let [west, east, west_observed, east_observed] = ports.addresses[..] else {
        panic!("four addresses");
    };
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.join("consoles"));
    let mut table_plan = plan(
        RALLY,
        "rally-table",
        link_address,
        &[("rally-player-west", west), ("rally-player-east", east)],
    );
    table_plan.artifact = artifact(RALLY, &["--observe"]);
    table_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&table_plan.instance_id, link, Some(ingress));
    let mut instances = vec![launcher.launch(&table_plan).expect("the table starts")];
    for (player, address, observed) in [
        ("rally-player-west", west, west_observed),
        ("rally-player-east", east, east_observed),
    ] {
        let mut player_plan = plan(RALLY, player, address, &[("rally-table", link_address)]);
        player_plan.artifact = artifact(RALLY, &observed_at(observed));
        player_plan.settings = token_setting();
        instances.push(launcher.launch(&player_plan).expect("the player starts"));
    }
    (
        launcher,
        instances,
        vec![ingress_address, west_observed, east_observed],
        ports,
    )
}

/// The consoles of `instances`, for a failing assertion's message.
fn consoles(instances: &[Box<dyn spindle_target::Running>]) -> String {
    instances
        .iter()
        .map(|instance| {
            format!(
                "{}:\n{}",
                instance.instance_id(),
                console(instance.as_ref())
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// story:component-process-observe: rally split into three processes, the table observed on its
/// ingress and each player on `--observe-listen`; once linked, each answers the four routes `200`,
/// and its topology holds the commands of its own domain and none of another.
#[test]
fn each_rally_process_answers_the_four_routes() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (_launcher, instances, addresses, _ports) =
        observed_rally("each_rally_process_answers_the_four_routes", dir.path());

    let owned: [&[&str]; 3] = [
        &[
            "rally.table.MovePaddle",
            "rally.table.OpenMatch",
            "rally.table.Tick",
        ],
        &["rally.west.ObserveBall"],
        &["rally.east.ObserveBall"],
    ];
    for (address, owned) in addresses.iter().zip(owned) {
        let (status, metrics) = scraped(*address, "/__spindle/metrics", left());
        assert!(
            status == 200 && metrics.contains("spindle_metrics_series_mode"),
            "{address}: {status} {metrics}\n{}",
            consoles(&instances)
        );
        let (status, families) = scraped(*address, "/__spindle/metrics/families", left());
        let families: Value = serde_json::from_str(&families)
            .unwrap_or_else(|error| panic!("{address}: {status} {error}: {families}"));
        assert!(
            status == 200
                && families["families"]
                    .as_array()
                    .is_some_and(|f| !f.is_empty()),
            "{address}: {status} {families}"
        );
        let (status, requests) = scraped(*address, "/__spindle/requests", left());
        let requests: Value = serde_json::from_str(&requests)
            .unwrap_or_else(|error| panic!("{address}: {status} {error}: {requests}"));
        assert_eq!(
            (status, &requests["format"]),
            (200, &json!("spindle-requests/1")),
            "{address}: {requests}"
        );
        let (status, topology) = scraped(*address, "/__spindle/topology", left());
        assert_eq!(status, 200, "{address}: {topology}");
        assert_eq!(
            command_nodes(&topology),
            owned
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>(),
            "{address}: the topology holds its own commands only: {topology}"
        );
    }
}

/// story:component-process-observe: rally split into three observed processes and rally served
/// in one with `--observe` are sent the same `OpenMatch` and [`COUNTED_TICKS`] `Tick` commands,
/// each answered before the next. The `(command, outcome)` series of `spindle_commands_total`
/// over the three split scrapes are those of the one process, each summing to its sample there,
/// and each split process holds at least one.
#[test]
fn the_split_counts_add_up() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (_launcher, instances, addresses, _ports) =
        observed_rally("the_split_counts_add_up", dir.path());
    let (_served, served) = served_rally(left(), &["--observe"]);

    let open = json!({"match_id": "m1", "target_score": 2});
    let tick = json!({"match_id": "m1"});
    let commands = std::iter::once(("rally.table.OpenMatch", open)).chain(std::iter::repeat_n(
        ("rally.table.Tick", tick),
        COUNTED_TICKS,
    ));
    for (index, (command, input)) in commands.enumerate() {
        let sent = route(RALLY, "rally-table", command, &input);
        let one = call(served, &sent, Some(&input), left());
        let split = call(addresses[0], &sent, Some(&input), left());
        assert!(
            (200..300).contains(&one.0) && split.0 == one.0,
            "command {index}, {command}: the split run answered {split:?}, the one process \
             {one:?}\n{}",
            consoles(&instances)
        );
    }

    let mut summed = BTreeMap::<(String, String), u64>::new();
    for address in &addresses {
        let (status, body) = scraped(*address, "/__spindle/metrics", left());
        assert_eq!(status, 200, "{address}: {body}");
        let counted = commands_total(&body);
        assert!(
            !counted.is_empty(),
            "the process at {address} counts a command:\n{body}"
        );
        for (series, count) in counted {
            *summed.entry(series).or_default() += count;
        }
    }
    let (status, body) = scraped(served, "/__spindle/metrics", left());
    assert_eq!(status, 200, "the served run: {body}");
    assert_eq!(
        summed,
        commands_total(&body),
        "the split processes' spindle_commands_total, summed, is the one process's"
    );
}

/// story:component-process-observe (D6): `adversary-served-cascade` split, `desk` on its ingress
/// and `audit`, reached in process only, answering by default and observed on `--observe-listen`.
/// One `Take` to `desk` has `audit-taken` invoke `Audit`, whose outcome `rejected` asks its cause:
/// `audit` counts that answer on its observe listener's recorder, in its metrics and its topology's
/// `asks` edge.
#[test]
fn a_component_without_an_ingress_counts_its_external_answers() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let ports = ports(
        "a_component_without_an_ingress_counts_its_external_answers",
        2,
    );
    let [audit_address, observed] = ports.addresses[..] else {
        panic!("two addresses");
    };
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (desk_link, desk_address) = bound();
    let (ingress, ingress_address) = bound();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let mut desk_plan = plan(CASCADE, "desk", desk_address, &[("audit", audit_address)]);
    desk_plan.settings = ingress_settings(ingress_address);
    launcher.hand(&desk_plan.instance_id, desk_link, Some(ingress));
    let desk = launcher.launch(&desk_plan).expect("the desk starts");
    let mut audit_plan = plan(CASCADE, "audit", audit_address, &[]);
    let mut flags = vec!["--answer-default".to_owned()];
    flags.extend(observed_at(observed));
    audit_plan.artifact = artifact(CASCADE, &flags);
    audit_plan.settings = token_setting();
    let audit = launcher.launch(&audit_plan).expect("the audit starts");
    let texts = || {
        format!(
            "desk:\n{}\naudit:\n{}",
            console(desk.as_ref()),
            console(audit.as_ref())
        )
    };

    let input = json!({"request_id": "r1"});
    let take = route(CASCADE, "desk", "relay.desk.Take", &input);
    let taken = call(ingress_address, &take, Some(&input), left());
    assert!(
        (200..300).contains(&taken.0),
        "Take: {taken:?}\n{}",
        texts()
    );
    let (status, metrics) = scraped(observed, "/__spindle/metrics", left());
    let counted = r#"spindle_external_causes_total{command="relay.audit.Audit",outcome="rejected",source="default"} 1"#;
    assert!(
        status == 200 && metrics.lines().any(|line| line == counted),
        "{counted} among {status} {metrics}\n{}",
        texts()
    );
    let (status, topology) = scraped(observed, "/__spindle/topology", left());
    let topology: Value = serde_json::from_str(&topology)
        .unwrap_or_else(|error| panic!("{status} {error}: {topology}"));
    let asks = topology["edges"]
        .as_array()
        .expect("edges")
        .iter()
        .filter(|edge| edge["kind"] == "asks" && edge["from"] == "command:relay.audit.Audit")
        .collect::<Vec<_>>();
    assert!(
        asks.len() == 1 && asks[0]["traffic"]["count"] == 1,
        "one asks edge from Audit counting 1: {topology}"
    );
}
