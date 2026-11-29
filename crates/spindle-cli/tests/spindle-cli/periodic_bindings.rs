//! A served `run` fires the periodic bindings it hosts on the wall clock, each binding's host
//! context read from the settings `host_context_<field>` (`story:periodic-bindings-in-run`).
//!
//! Each case runs rally served on `laptop.toml`, every component in one process, from the
//! workspace with no `SPINDLE_` variable but the ones it names. Every process is held by a guard
//! that kills it when dropped, and every wait has a hard bound below the runner's kill.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use clap::CommandFactory;
use serde_json::{Value, json};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a served run may take to print where it listens, and a request to be answered.
const START_WITHIN: Duration = Duration::from_secs(20);
/// How long after `OpenMatch` a tick must have moved the match (rally ticks every second).
const TICKED_WITHIN: Duration = Duration::from_secs(5);
/// How long a case waits, after `OpenMatch`, to see that no tick moved the match.
const STILL_AFTER: Duration = Duration::from_millis(2500);
const _: () = assert!(
    START_WITHIN.as_millis() * 2 + TICKED_WITHIN.as_millis() + STILL_AFTER.as_millis()
        < KILL.as_millis(),
    "each case waits for the listening line, for at most two requests under START_WITHIN each, \
     and then either TICKED_WITHIN or STILL_AFTER, below the runner's kill"
);

const RALLY: &str = "examples/rally/ess";
const LAPTOP: &str = "examples/environments/laptop.toml";
const PAGE: &str = "website/docs/examples/rally.md";
/// The variable the setting `host_context_match_id` arrives in.
const VARIABLE: &str = "SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// A child process killed and reaped when dropped.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A served run of rally: the process, where it listens, and every stderr line it wrote so far.
struct Served {
    _child: Guard,
    address: SocketAddr,
    stderr: Arc<Mutex<Vec<String>>>,
}

impl Served {
    fn stderr(&self) -> Vec<String> {
        self.stderr
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// `b10x-spindle run <rally> --environment laptop.toml` with `arguments` after it and no
/// `SPINDLE_` variable but `variables`, once it prints where it listens.
fn served(arguments: &[&str], variables: &[(&str, &str)]) -> Served {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command
        .current_dir(root())
        .args(["run", RALLY, "--environment", LAPTOP])
        .args(arguments);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("SPINDLE_") {
            command.env_remove(name);
        }
    }
    for (name, value) in variables {
        command.env(name, value);
    }
    let mut child = Guard(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts"),
    );
    let stdout = child.0.stdout.take().expect("stdout is piped");
    let stderr = child.0.stderr.take().expect("stderr is piped");
    let lines = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::clone(&lines);
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            written
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(line);
        }
    });
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver.recv_timeout(START_WITHIN).unwrap_or_else(|error| {
        panic!(
            "the served run printed no line: {error}; stderr:\n{}",
            lines
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .join("\n")
        )
    });
    let ready: Value =
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?} is not JSON: {error}"));
    let address = ready["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("the served run names no address: {ready}"));
    Served {
        _child: child,
        address,
        stderr: lines,
    }
}

/// The method and path of `operation`'s route on the table, each path variable filled from
/// `input`.
fn route(operation: &str, input: &Value) -> (String, String) {
    let ir = spindle_spec::load(&root().join(RALLY))
        .expect("rally compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &["rally-table".to_owned()], None)
        .expect("the table's surface is routed");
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

/// One request to `address`, its status and body, answered within [`START_WITHIN`].
fn call(address: SocketAddr, method: &str, path: &str, body: Option<&Value>) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("the run takes a connection");
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nContent-Type: \
         application/json\r\nContent-Length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    )
    .expect("the request is written");
    stream
        .set_read_timeout(Some(START_WITHIN))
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

/// Opens the match `m1` on `served`.
fn open_match(served: &Served) {
    let input = json!({"match_id": "m1", "target_score": 2});
    let (method, path) = route("rally.table.OpenMatch", &input);
    let (status, body) = call(served.address, &method, &path, Some(&input));
    assert!(
        (200..300).contains(&status),
        "OpenMatch answered {status} {body:?}; stderr:\n{}",
        served.stderr().join("\n")
    );
}

/// The `state` of the match `m1` that `MatchState` answers on `served`.
fn state(served: &Served) -> String {
    let (method, path) = route("rally.table.MatchState", &json!({"match_id": "m1"}));
    let (status, body) = call(served.address, &method, &path, None);
    assert_eq!(status, 200, "MatchState answered {body:?}");
    let answer: Value =
        serde_json::from_str(&body).unwrap_or_else(|error| panic!("{body:?}: {error}"));
    let row = answer
        .get("rows")
        .and_then(|rows| rows.get(0))
        .unwrap_or(&answer);
    row["state"]
        .as_str()
        .unwrap_or_else(|| panic!("MatchState has no state: {answer}"))
        .to_owned()
}

/// `a_served_run_ticks_rally` (D1, D3, D4): rally served with the setting, sent one `OpenMatch`
/// and no `Tick`: within [`TICKED_WITHIN`] the match is no longer `Serving`.
#[test]
fn a_served_run_ticks_rally() {
    let served = served(&[], &[(VARIABLE, "m1")]);
    open_match(&served);
    let deadline = Instant::now() + TICKED_WITHIN;
    loop {
        let now = state(&served);
        if now != "Serving" {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "MatchState is still Serving {TICKED_WITHIN:?} after OpenMatch; stderr:\n{}",
            served.stderr().join("\n")
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        !served.stderr().iter().any(|line| line.contains(VARIABLE)),
        "with the setting, no line names it as missing:\n{}",
        served.stderr().join("\n")
    );
}

/// `a_missing_context_field_is_named` (D2): rally served without the setting writes one stderr
/// line naming `tick`, `match_id` and the variable, and goes on: the match stays `Serving`
/// [`STILL_AFTER`] after `OpenMatch`.
#[test]
fn a_missing_context_field_is_named() {
    let served = served(&[], &[]);
    open_match(&served);
    std::thread::sleep(STILL_AFTER);
    assert_eq!(state(&served), "Serving", "no tick ran without the setting");
    let lines = served.stderr();
    let naming = lines
        .iter()
        .filter(|line| line.contains(VARIABLE))
        .collect::<Vec<_>>();
    assert_eq!(
        naming.len(),
        1,
        "one line names {VARIABLE}:\n{}",
        lines.join("\n")
    );
    for named in ["tick", "match_id"] {
        assert!(naming[0].contains(named), "{:?} names {named}", naming[0]);
    }
}

/// `a_stepped_clock_fires_no_tick` (D5): `run --clock` with the setting, sent `OpenMatch`, its
/// clock moved 10 s forward through `POST /api/clock`, then [`STILL_AFTER`] of real time: the
/// match stays `Serving`.
#[test]
fn a_stepped_clock_fires_no_tick() {
    let served = served(&["--clock", "2026-02-01T00:00:00Z"], &[(VARIABLE, "m1")]);
    open_match(&served);
    let (status, body) = call(
        served.address,
        "POST",
        "/api/clock",
        Some(&json!({"at": "2026-02-01T00:00:10Z"})),
    );
    assert_eq!(status, 200, "POST /api/clock answered {body:?}");
    std::thread::sleep(STILL_AFTER);
    assert_eq!(
        state(&served),
        "Serving",
        "a run on a stepped clock fires no tick; stderr:\n{}",
        served.stderr().join("\n")
    );
}

/// The long help of `run`'s argument `id`.
fn argument_help(run: &clap::Command, id: &str) -> String {
    run.get_arguments()
        .find(|argument| argument.get_id() == id)
        .unwrap_or_else(|| panic!("run has the argument {id}"))
        .get_long_help()
        .or_else(|| {
            run.get_arguments()
                .find(|argument| argument.get_id() == id)
                .and_then(clap::Arg::get_help)
        })
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// `the_run_help_names_the_context_setting` (D7): `run --help` names `host_context_<field>`,
/// its `--component` text no longer says "No periodic binding fires.", and its `--stdin` and
/// `--clock` texts still say they fire none.
#[test]
fn the_run_help_names_the_context_setting() {
    let output = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .args(["run", "--help"])
        .output()
        .expect("b10x-spindle runs");
    assert!(output.status.success(), "run --help exits 0");
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(
        help.contains("host_context_<field>"),
        "run --help names host_context_<field>"
    );
    assert!(
        !help.contains("No periodic binding fires."),
        "run --help no longer says that no periodic binding fires"
    );

    let cli = spindle_cli::cli::Cli::command();
    let run = cli
        .get_subcommands()
        .find(|command| command.get_name() == "run")
        .expect("the run command");
    let component = argument_help(run, "component");
    assert!(
        !component.contains("No periodic binding fires."),
        "--component: {component}"
    );
    for id in ["stdin", "clock"] {
        let text = argument_help(run, id);
        assert!(
            text.contains("no periodic binding"),
            "--{id} still says it fires no periodic binding: {text}"
        );
    }
}

/// `the_rally_page_names_the_context_setting` (D7): the rally page names the variable and no
/// longer says that `run --component` fires no periodic binding.
#[test]
fn the_rally_page_names_the_context_setting() {
    let page = std::fs::read_to_string(root().join(PAGE)).expect("the rally page");
    assert!(page.contains(VARIABLE), "{PAGE} names {VARIABLE}");
    assert!(
        !page.contains("fires no periodic binding"),
        "{PAGE} no longer says run --component fires no periodic binding"
    );
}
