//! `run --component` answers the external causes its environment binds as a served `run` answers
//! them (`story:run-component-answers-external-causes`): a cause bound to an `[http.<name>]` call
//! is asked of that call, and `--decisions`, `--answer-default` and the environment's
//! `[decisions]` table answer the others; a cause nothing answers exits 1 before listening, with
//! the host's message. `play --component` keeps refusing every external cause.
//!
//! Each case runs `probe` of `tests/fixtures/served-http-cause` on `laptop-processes.toml` with
//! `channel = tcp`, as `adversary_w45_u2.rs` does. Every child is held by a [`Guard`] that kills
//! it when dropped, every wait is bounded by [`START_WITHIN`], and every desk listens on
//! `127.0.0.1`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long a process may take to listen, to answer or to end.
const START_WITHIN: Duration = Duration::from_secs(10);
const _: () = assert!(
    3 * START_WITHIN.as_secs() < KILL.as_secs(),
    "a case waits on at most three bounds, below the kill"
);

const HTTP_CAUSE: &str = "crates/spindle-cli/tests/fixtures/served-http-cause";
const SPLIT_HTTP_CAUSE: &str = "crates/spindle-cli/tests/fixtures/split-http-cause";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const ASK: &str = "probe.approval.Ask";
const CAPABILITY: &str = "external.probe.approval.Ask.approved";
const TOKEN: &str = "split-causes-token";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// One request the desk was sent: its body.
pub(super) type Received = Value;

/// How the desk answers every request: this status and `{"holds": true}`.
pub(super) struct Desk {
    address: SocketAddr,
    received: Arc<Mutex<Vec<Received>>>,
}

impl Desk {
    /// A desk on `127.0.0.1:0` answering each request with `status` and `{"holds": true}`.
    pub(super) fn start(status: u16) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the desk binds");
        let address = listener.local_addr().expect("the desk has an address");
        let received = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&received);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let recorded = Arc::clone(&recorded);
                std::thread::spawn(move || answer(stream, &recorded, status));
            }
        });
        Self { address, received }
    }

    pub(super) fn url(&self) -> String {
        format!("http://{}/decide", self.address)
    }

    pub(super) fn received(&self) -> Vec<Received> {
        self.received.lock().expect("the desk's record").clone()
    }
}

/// Reads one request from `stream`, records its body, and answers `status` `{"holds": true}`.
fn answer(stream: TcpStream, recorded: &Mutex<Vec<Received>>, status: u16) {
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
    let reply = json!({"holds": true}).to_string();
    let _ = write!(
        reader.into_inner(),
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{reply}",
        reply.len()
    );
}

/// `probe.approval.Ask` with `request_id` `r1` sent to `address` (`Host` its own address,
/// `Authorization: Bearer <token>` where given): the status and the JSON body, or 0 and `null`
/// where no answer came within [`START_WITHIN`].
pub(super) fn ask(address: SocketAddr, token: Option<&str>) -> (u16, Value) {
    let ir = spindle_spec::load(&root().join(HTTP_CAUSE))
        .expect("the fixture compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &["probe".to_owned()], None)
        .expect("probe's surface is routed");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == ASK)
        .expect("a route for Ask");
    let input = json!({"request_id": "r1", "amount": 7});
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
    stream
        .set_read_timeout(Some(START_WITHIN))
        .expect("a timeout");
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
struct Guard {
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
    /// The first stdout line, which must come within [`START_WITHIN`].
    fn first_line(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(START_WITHIN)
            .unwrap_or_else(|error| {
                panic!(
                    "no line within {START_WITHIN:?} ({error}); stderr:\n{}",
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

    /// The exit code, which must come within [`START_WITHIN`].
    fn ended(&mut self) -> Option<i32> {
        let deadline = Instant::now() + START_WITHIN;
        loop {
            if let Some(status) = self.child.try_wait().expect("observable") {
                // Let the readers take what is left.
                std::thread::sleep(Duration::from_millis(100));
                return status.code();
            }
            assert!(
                Instant::now() < deadline,
                "the process did not end within {START_WITHIN:?}; stdout:\n{}\nstderr:\n{}",
                self.out(),
                self.err()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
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

/// `laptop-processes.toml` with `channel` bound to `channel` and its `external.*` line replaced
/// by `external`, a TOML text of `[provides]` keys and the tables after them, written to `name`
/// in `directory`; its path.
fn document(directory: &tempfile::TempDir, name: &str, channel: &str, external: &str) -> String {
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
    text.push('\n');
    text.push_str(external);
    let path = directory.path().join(name);
    std::fs::write(&path, text).expect("the environment is written");
    path.to_str().expect("UTF-8").to_owned()
}

/// The `[provides]` keys and the `[http.approval-desk]` table binding `probe`'s cause to `url`,
/// every other cause to `operator-prompt`.
fn bound_to(url: &str) -> String {
    format!(
        "\"{CAPABILITY}\" = [\"approval-desk\"]\n\"external.*\" = [\"operator-prompt\"]\n\n\
         [http.approval-desk]\nmethod = \"POST\"\nurl = \"{url}\"\ntimeout_ms = 1000\n"
    )
}

/// Every cause bound to `operator-prompt`.
const OPERATOR_PROMPT: &str = "\"external.*\" = [\"operator-prompt\"]\n";

/// A port on `127.0.0.1` nobody listens on now, for an ingress the child binds itself.
fn free_ingress() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    listener.local_addr().expect("bound")
}

/// `run --component <name>` of `spec` on `environment` with `flags`, listening on
/// `127.0.0.1:0` and serving its ingress at `ingress`.
fn split(spec: &str, environment: &str, name: &str, flags: &[&str], ingress: SocketAddr) -> Guard {
    let mut arguments = vec!["run", spec, "--environment", environment];
    arguments.extend_from_slice(flags);
    start(spindle(
        &arguments,
        &[
            ("SPINDLE_COMPONENT", name.to_owned()),
            ("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()),
            ("SPINDLE_SETTING_INGRESS", ingress.to_string()),
            ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
        ],
    ))
}

/// `run --component probe` of `served-http-cause` on `environment` with `flags` listens and
/// answers `probe.approval.Ask` on its ingress: the status and the body.
fn split_answer(environment: &str, flags: &[&str]) -> (u16, Value) {
    let ingress = free_ingress();
    let probe = split(HTTP_CAUSE, environment, "probe", flags, ingress);
    let line = probe.first_line();
    assert!(
        line.get("listening").is_some(),
        "run --component probe {flags:?} listens: {line}; stderr:\n{}",
        probe.err()
    );
    ask(ingress, Some(TOKEN))
}

/// D1: with the desk answering `503`, the split `probe` answers `501`, as a served run answers a
/// failed call.
#[test]
fn a_split_call_that_fails_is_answered_as_served() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Desk::start(503);
    let environment = document(&dir, "split.toml", "tcp", &bound_to(&desk.url()));
    let (status, body) = split_answer(&environment, &[]);
    assert_eq!(status, 501, "a failed call is answered 501: {body}");
    assert_eq!(desk.received().len(), 1, "the call was asked once");
}

/// D2: the cause bound to `operator-prompt`, `run --component probe --answer-default` listens and
/// answers `probe.approval.Ask` `not-approved`.
#[test]
fn run_component_answers_by_default() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment = document(&dir, "split.toml", "tcp", OPERATOR_PROMPT);
    let (status, body) = split_answer(&environment, &["--answer-default"]);
    assert_eq!(
        body["outcome"], "not-approved",
        "the default branch answers: {status} {body}"
    );
}

/// D2: the cause bound to `operator-prompt`, `run --component probe --decisions <file>` with
/// `approved = true` listens and answers `approved`.
#[test]
fn run_component_answers_from_a_decisions_flag() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment = document(&dir, "split.toml", "tcp", OPERATOR_PROMPT);
    let decisions = dir.path().join("decisions.toml");
    std::fs::write(&decisions, "approved = true\n").expect("written");
    let (status, body) = split_answer(
        &environment,
        &["--decisions", decisions.to_str().expect("UTF-8")],
    );
    assert!((200..300).contains(&status), "{status} {body}");
    assert_eq!(body["outcome"], "approved", "{body}");
}

/// D2: the cause bound to `decisions-file`, the file the environment's `[decisions]` table names
/// holding `approved = true`: `run --component probe` listens, names no `[decisions]` table on
/// stderr, and answers `approved`.
#[test]
fn run_component_answers_from_the_decisions_table() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let decisions = dir.path().join("decisions.toml");
    std::fs::write(&decisions, "approved = true\n").expect("written");
    let environment = document(
        &dir,
        "split.toml",
        "tcp",
        &format!(
            "\"external.*\" = [\"decisions-file\"]\n\n[decisions]\nfile = \"{}\"\n",
            decisions.display()
        ),
    );
    let ingress = free_ingress();
    let probe = split(HTTP_CAUSE, &environment, "probe", &[], ingress);
    let line = probe.first_line();
    assert!(
        line.get("listening").is_some(),
        "run --component probe listens: {line}; stderr:\n{}",
        probe.err()
    );
    let (status, body) = ask(ingress, Some(TOKEN));
    assert!((200..300).contains(&status), "{status} {body}");
    assert_eq!(body["outcome"], "approved", "{body}");
    assert!(
        !probe.err().contains("[decisions]"),
        "the table is read, not refused: {}",
        probe.err()
    );
}

/// D4: the cause bound to `operator-prompt` and no flag: exit 1 with the host's message, before
/// anything listens.
#[test]
fn an_unanswered_cause_exits_before_listening() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment = document(&dir, "split.toml", "tcp", OPERATOR_PROMPT);
    let mut probe = split(HTTP_CAUSE, &environment, "probe", &[], free_ingress());
    assert_eq!(
        probe.ended(),
        Some(1),
        "stdout:\n{}\nstderr:\n{}",
        probe.out(),
        probe.err()
    );
    assert!(
        probe.err().contains("this host answers no external cause"),
        "the host's message: {}",
        probe.err()
    );
    assert!(
        !probe.out().contains("listening"),
        "nothing listened: {}",
        probe.out()
    );
}

/// D3, a guard: `play --component probe` on the document whose cause is bound to a call exits 1
/// naming the cause and that `play --component` answers none; with a `[decisions]` table it exits
/// 1 naming the table.
#[test]
fn play_component_still_refuses_external_causes() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let desk = Desk::start(200);
    let bound = document(&dir, "bound.toml", "tcp", &bound_to(&desk.url()));
    let tabled = document(
        &dir,
        "tabled.toml",
        "tcp",
        "\"external.*\" = [\"decisions-file\"]\n\n[decisions]\nfile = \"answers.toml\"\n",
    );
    for (environment, named) in [
        (
            &bound,
            &[CAPABILITY, "play --component answers no external cause"][..],
        ),
        (&tabled, &["[decisions]", "answers.toml"][..]),
    ] {
        let mut play = start(spindle(
            &[
                "play",
                HTTP_CAUSE,
                "--environment",
                environment,
                "--component",
                "probe",
                "--listen",
                "127.0.0.1:0",
            ],
            &[],
        ));
        assert_eq!(
            play.ended(),
            Some(1),
            "{environment}: stdout:\n{}\nstderr:\n{}",
            play.out(),
            play.err()
        );
        for named in named {
            assert!(
                play.err().contains(named),
                "{environment}: the refusal names {named:?}: {}",
                play.err()
            );
        }
    }
    assert!(desk.received().is_empty(), "no call was asked");
}

/// D1, a guard: on `split-http-cause`, whose `probe` cause is bound to a call whose `secret_env`
/// names a variable left unset, `run --component clerk` listens, since `clerk` binds no call;
/// a served `run` of the same document exits 1 naming the variable.
#[test]
fn another_components_call_is_not_bound_here() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let unset = "SPINDLE_SPLIT_CAUSES_UNSET_SECRET";
    let environment = document(
        &dir,
        "split.toml",
        "tcp",
        &format!(
            "{}secret_env = \"{unset}\"\n",
            bound_to("http://127.0.0.1:9/decide")
        ),
    );
    let clerk = split(SPLIT_HTTP_CAUSE, &environment, "clerk", &[], free_ingress());
    let line = clerk.first_line();
    assert!(
        line.get("listening").is_some(),
        "run --component clerk listens: {line}; stderr:\n{}",
        clerk.err()
    );
    let mut served = start(spindle(
        &[
            "run",
            SPLIT_HTTP_CAUSE,
            "--environment",
            &environment,
            "--port",
            "0",
        ],
        &[],
    ));
    assert_eq!(
        served.ended(),
        Some(1),
        "stdout:\n{}\nstderr:\n{}",
        served.out(),
        served.err()
    );
    assert!(
        served.err().contains(unset),
        "the served run names the unset variable: {}",
        served.err()
    );
}

/// D5: `run --help`, every run of whitespace collapsed to one space, names how long a call blocks
/// the component and how long a peer waits, that a view read waits behind a call under
/// `--component`, and that a signal gives up a call under way; and no longer says
/// `run --component` answers no external cause.
#[test]
fn run_help_names_the_call_wait() {
    let output = spindle(&["run", "--help"], &[])
        .stdin(Stdio::null())
        .output()
        .expect("b10x-spindle runs");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let help = String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for named in [
        "A call blocks the component for up to its `timeout_ms`, at most 30 s",
        "a peer waits at most 10 s for what its command led to here",
        "A view read waits behind a call too: the component answers reads on the thread that \
         runs its commands",
        "SIGINT or SIGTERM exits 130 or 143, a call under way given up at once, its command \
         failing as undecided",
    ] {
        assert!(help.contains(named), "the help names {named:?}: {help}");
    }
    assert!(
        !help.contains("`run --component` answers no external cause"),
        "{help}"
    );
}
