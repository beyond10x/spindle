//! Adversary cases of wave 46 U1 (`story:periodic-bindings-in-run`), served `run` of rally on
//! `laptop.toml`: D6 (a refused tick is one stderr line naming the binding and the refusal) and
//! D5 (a reset keeps the bindings). Every process is held by a guard that kills it when dropped,
//! and every wait has a hard bound below the runner's kill.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a served run may take to print where it listens, and a request to be answered.
const START_WITHIN: Duration = Duration::from_secs(10);
/// How long a tick may take to show (rally ticks every second, the first after one period).
const TICKED_WITHIN: Duration = Duration::from_secs(5);
const _: () = assert!(
    START_WITHIN.as_millis() * 4 + TICKED_WITHIN.as_millis() < KILL.as_millis(),
    "each case waits for the listening line, at most three requests and one tick, below the kill"
);

const RALLY: &str = "examples/rally/ess";
const LAPTOP: &str = "examples/environments/laptop.toml";
const VARIABLE: &str = "SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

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

/// `b10x-spindle run <rally> --environment laptop.toml` with no `SPINDLE_` variable but
/// `variables`, once it prints where it listens.
fn served(variables: &[(&str, &str)]) -> Served {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command
        .current_dir(root())
        .args(["run", RALLY, "--environment", LAPTOP]);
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
    let line = receiver
        .recv_timeout(START_WITHIN)
        .expect("the served run prints where it listens");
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

fn state(served: &Served) -> Option<String> {
    let (method, path) = route("rally.table.MatchState", &json!({"match_id": "m1"}));
    let (status, body) = call(served.address, &method, &path, None);
    if status != 200 {
        return None;
    }
    let answer: Value = serde_json::from_str(&body).ok()?;
    let row = answer
        .get("rows")
        .and_then(|rows| rows.get(0))
        .unwrap_or(&answer);
    row.get("state")?.as_str().map(str::to_owned)
}

/// D6: a served run with the setting and no `OpenMatch`: rally's tick is refused `no-such-match`
/// every second, and each refusal is one stderr line naming the binding `tick` and the refusal.
#[test]
fn adversary_a_served_run_names_a_refused_tick() {
    let served = served(&[(VARIABLE, "m1")]);
    let until = Instant::now() + TICKED_WITHIN;
    let named = |lines: &[String]| {
        lines.iter().any(|line| {
            line.contains("rally.table.Tick")
                && line.contains("(tick)")
                && line.contains("no-such-match")
        })
    };
    while !named(&served.stderr()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        named(&served.stderr()),
        "no stderr line names the refused tick within {TICKED_WITHIN:?}:\n{}",
        served.stderr().join("\n")
    );
}

/// D5: "a reset keeps the bindings": after `POST /api/reset` empties the stores, a match opened
/// again is still moved by the tick, with no `Tick` sent.
#[test]
fn adversary_a_reset_keeps_the_ticks() {
    let served = served(&[(VARIABLE, "m1")]);
    let (status, body) = call(served.address, "POST", "/api/reset", None);
    assert!(
        (200..300).contains(&status),
        "POST /api/reset answered {status} {body:?}; stderr:\n{}",
        served.stderr().join("\n")
    );
    open_match(&served);
    let until = Instant::now() + TICKED_WITHIN;
    loop {
        let now = state(&served);
        if now.as_deref().is_some_and(|state| state != "Serving") {
            break;
        }
        assert!(
            Instant::now() < until,
            "MatchState is {now:?} {TICKED_WITHIN:?} after a reset and OpenMatch; stderr:\n{}",
            served.stderr().join("\n")
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// D6 against the dead-letter store: a served rally run with the setting and no match yet has its
/// tick refused `no-such-match` once a second, by design (D6), and each refusal is kept as a dead
/// letter, as `website/docs/concepts/components-and-bindings.md` says ("A command a periodic
/// binding invoked is kept the same way, without an event") and spindle-host's
/// `adv_w31_u8_a_refused_tick_is_kept_without_an_event_and_replayed_as_a_tick` asserts.
///
/// This case first asserted that refused ticks do not fill the dead-letter store (fewer than two
/// after 3.5 s), since the next period retries a tick and the store grows by one a second while no
/// match is open. That assertion was withdrawn: it contradicts the documented contract, which this
/// story does not change. A later story decides whether refused ticks should fill the dead-letter
/// store; until then this case holds the contract as documented.
#[test]
fn adversary_a_refused_tick_is_kept_as_the_docs_say() {
    let served = served(&[(VARIABLE, "m1")]);
    std::thread::sleep(Duration::from_millis(3500));
    let (status, body) = call(served.address, "GET", "/api/dead-letters", None);
    assert_eq!(status, 200, "GET /api/dead-letters answered {body:?}");
    let answer: Value =
        serde_json::from_str(&body).unwrap_or_else(|error| panic!("{body:?}: {error}"));
    let letters = answer["dead_letters"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        !letters.is_empty(),
        "no dead letter after 3.5 s of rally's tick refused before its first OpenMatch: {answer}"
    );
    for letter in &letters {
        assert_eq!(letter["command"], "rally.table.Tick", "{letter}");
        assert_eq!(letter["outcome"], "no-such-match", "{letter}");
        assert_eq!(letter["binding"], "tick", "{letter}");
    }
}
