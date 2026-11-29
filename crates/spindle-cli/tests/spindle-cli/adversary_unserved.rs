//! Adversarial cases for `run` serving what runs and answering the rest `501`.
//!
//! `tests/fixtures/adversary_unserved` declares one command, `WriteNote`, which runs, and two
//! views: `AllNotes`, which the host reads, and `KeptNotes`, whose filter reads the length of
//! a text field (`text.count`), which the host does not read.
//! `tests/fixtures/adversary_unserved-http.yaml` binds `AllNotes` to `GET /notes` with a CSV
//! representation, which this ingress does not serve (it was `body: array` until
//! `story:ess-099-path-types-and-wrapped-views` served that).
//! `tests/fixtures/adversary_escalate` binds one event to a command twice: `audit-note` with
//! `on_failure: escalate` and `index-note` with `on_failure: retry`; the command fails.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const UNSERVED: &str = "crates/spindle-cli/tests/fixtures/adversary_unserved";
const UNSERVED_HTTP: &str = "crates/spindle-cli/tests/fixtures/adversary_unserved-http.yaml";
const ESCALATE: &str = "crates/spindle-cli/tests/fixtures/adversary_escalate";
const PARTIAL: &str = "crates/spindle-cli/tests/fixtures/partial";
const LAPTOP: &str = "examples/environments/laptop.toml";
const COMPONENT: &str = "pad";

const WRITE_NOTE: &str = "notes.pad.WriteNote";
const ALL_NOTES: &str = "notes.pad.AllNotes";
const KEPT_NOTES: &str = "notes.pad.KeptNotes";
const COPY_NOTE: &str = "notes.pad.CopyNote";
/// What `run` names an `AllNotes` route with a CSV representation by: a construct it does not serve.
const CSV: &str = "a view whose query selects another representation of its rows, such as CSV";

const STARTUP: Duration = Duration::from_secs(60);
const ANSWER: Duration = Duration::from_secs(10);
const EXIT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(20);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temporary directory")
}

/// The `OpenAPI` document ESS projects for `pad`, with `binding` where one is given.
struct Contract(Value);

impl Contract {
    fn load(spec: &str, binding: Option<&str>) -> Self {
        let loaded = spindle_spec::load(&root().join(spec)).expect("the fixture compiles");
        let ir = &loaded.ir;
        let component = ir
            .components()
            .values()
            .find(|component| component.name.as_str() == COMPONENT)
            .expect("the fixture declares the component");
        let binding = binding.map(|path| {
            let text = std::fs::read_to_string(root().join(path)).expect("the binding is read");
            let spec = ess_http::HttpSpec::from_yaml(&text).expect("the binding is YAML");
            let compiled = ess_http::compile(&spec, ir, &ess_gen::http::derived(ir))
                .unwrap_or_else(|diagnostics| panic!("the binding compiles: {diagnostics}"));
            ess_gen::http::Binding::new(compiled)
                .unwrap_or_else(|open| panic!("the binding is closed: {open}"))
        });
        let document = ess_gen::openapi::bound_json(ir, component, binding.as_ref());
        Self(serde_json::from_str(&document).expect("the projection is JSON"))
    }

    /// Every operation the contract declares: its id, method and path.
    fn operations(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for (path, item) in self.0["paths"].as_object().expect("paths") {
            for (method, operation) in item.as_object().expect("a path item") {
                if let Some(id) = operation["operationId"].as_str() {
                    out.push((id.to_owned(), method.to_uppercase(), path.clone()));
                }
            }
        }
        out
    }

    fn route(&self, id: &str) -> (String, String) {
        self.operations()
            .into_iter()
            .find(|(declared, _, _)| declared == id)
            .map(|(_, method, path)| (method, path))
            .unwrap_or_else(|| panic!("the contract declares no operation {id}"))
    }

    /// The statuses the contract declares for `id`.
    fn statuses(&self, id: &str) -> Vec<String> {
        let (method, path) = self.route(id);
        self.0["paths"][&path][method.to_lowercase()]["responses"]
            .as_object()
            .map(|responses| responses.keys().cloned().collect())
            .unwrap_or_default()
    }
}

#[derive(Clone, Default)]
struct Stderr(Arc<Mutex<Vec<String>>>);

impl Stderr {
    fn read(child: &mut Child) -> Self {
        let lines = Self::default();
        let stderr = child.stderr.take().expect("stderr is piped");
        let filled = lines.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                filled.0.lock().expect("the stderr lines").push(line);
            }
        });
        lines
    }

    fn lines(&self) -> Vec<String> {
        self.0.lock().expect("the stderr lines").clone()
    }

    fn until(&self, needle: &str) -> Vec<String> {
        let deadline = Instant::now() + ANSWER;
        loop {
            let lines = self.lines();
            if lines.iter().any(|line| line.contains(needle)) {
                return lines;
            }
            assert!(
                Instant::now() < deadline,
                "no stderr line contains {needle:?} within {ANSWER:?}: {lines:#?}"
            );
            std::thread::sleep(POLL);
        }
    }
}

/// A child process killed and waited on when dropped, on every path out of a test.
struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
    stderr: Stderr,
    _scratch: tempfile::TempDir,
}

impl Drop for Running {
    fn drop(&mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    fn start(arguments: &[&str], stdin: Stdio) -> Self {
        let scratch = scratch();
        let mut child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
            .current_dir(root())
            .env("TMPDIR", scratch.path())
            .args(arguments)
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts");
        let stderr = Stderr::read(&mut child);
        let stdin = child.stdin.take();
        Self {
            child,
            stdin,
            stderr,
            _scratch: scratch,
        }
    }

    fn signal(&self, signal: rustix::process::Signal) {
        rustix::process::kill_process(rustix::process::Pid::from_child(&self.child), signal)
            .expect("the signal is sent");
    }

    fn exited(&mut self) -> std::process::ExitStatus {
        let deadline = Instant::now() + EXIT;
        loop {
            if let Some(status) = self.child.try_wait().expect("waited on") {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "run did not exit within {EXIT:?}"
            );
            std::thread::sleep(POLL);
        }
    }
}

/// `run <spec>` serving HTTP; the running process and the address it listens on.
fn serve(spec: &str, arguments: &[&str]) -> (Running, SocketAddr) {
    let mut all = vec!["run", spec, "--environment", LAPTOP];
    all.extend_from_slice(arguments);
    let mut running = Running::start(&all, Stdio::null());
    let stdout = running.child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver
        .recv_timeout(STARTUP)
        .unwrap_or_else(|error| panic!("run printed no line within {STARTUP:?}: {error}"));
    let ready: Value = serde_json::from_str(&line).unwrap_or_else(|error| {
        panic!(
            "run's first line {line:?} is not JSON ({error}); stderr: {:#?}",
            running.stderr.lines()
        )
    });
    let address = ready["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("run's first line names no address: {ready}"));
    (running, address)
}

fn exchange(address: SocketAddr, method: &str, path: &str, body: Option<&str>) -> (u16, Value) {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    let body = body.unwrap_or_default();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .expect("the answer is read before the timeout");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("an answer with a head: {answer:?}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    let body = serde_json::from_str(body).unwrap_or(Value::String(body.to_owned()));
    (status, body)
}

/// The operations named on a `not served:` line of `stderr`.
fn listed(stderr: &[String], operations: &[(String, String, String)]) -> BTreeSet<String> {
    stderr
        .iter()
        .filter(|line| line.contains("not served:"))
        .flat_map(|line| {
            operations
                .iter()
                .filter(|(id, _, _)| line.contains(&format!("`{id}`")))
                .map(|(id, _, _)| id.clone())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The startup list names each operation that answers `501` and none that serves: every
/// operation of the contract is asked once, and the set that answered `501` is the set listed.
#[test]
fn adversary_startup_lists_exactly_the_operations_that_answer_501() {
    let contract = Contract::load(UNSERVED, None);
    let state = scratch();
    let file = state.path().join("state");
    let (running, address) = serve(UNSERVED, &["--state", file.to_str().expect("a UTF-8 path")]);
    let operations = contract.operations();
    let mut answered = BTreeSet::new();
    for (id, method, path) in &operations {
        let body = (id == WRITE_NOTE).then_some(r#"{"note_id": "n1", "text": "kept"}"#);
        let (status, answer) = exchange(address, method, path, body);
        if status == 501 {
            answered.insert(id.clone());
        }
        if id == KEPT_NOTES {
            assert_eq!(status, 501, "the host does not read this filter: {answer}");
        }
    }
    let listed = listed(&running.stderr.lines(), &operations);
    assert_eq!(
        listed,
        answered,
        "the operations listed at startup are the operations that answer 501; stderr: {:#?}",
        running.stderr.lines()
    );
}

/// A view this ingress cannot route keeps its route and is marked unserved, as a command is: the
/// run starts, lists the view at startup naming what it uses, answers it `501` naming the
/// construct, and serves the rest. The OpenAPI ESS projects for the binding declares no `501` for
/// the view, as it declares none for a view the host does not read, which also answers `501`.
#[test]
fn adversary_an_unroutable_view_answers_501_by_name() {
    let contract = Contract::load(UNSERVED, Some(UNSERVED_HTTP));
    assert!(
        !contract.statuses(ALL_NOTES).contains(&"501".to_owned()),
        "the contract declares no 501 for {ALL_NOTES}"
    );
    let state = scratch();
    let file = state.path().join("state");
    let (running, address) = serve(
        UNSERVED,
        &[
            "--http",
            UNSERVED_HTTP,
            "--state",
            file.to_str().expect("a UTF-8 path"),
        ],
    );
    let stderr = running.stderr.until(ALL_NOTES);
    assert!(
        stderr.iter().any(|line| line.contains("not served:")
            && line.contains(&format!("`{ALL_NOTES}`"))
            && line.contains(CSV)),
        "startup names the view and what it uses: {stderr:#?}"
    );
    let (method, path) = contract.route(WRITE_NOTE);
    let (status, answer) = exchange(
        address,
        &method,
        &path,
        Some(r#"{"note_id": "n1", "text": "kept"}"#),
    );
    assert_eq!(status, 202, "{answer}");
    let (method, path) = contract.route(ALL_NOTES);
    let (status, answer) = exchange(address, &method, &path, None);
    assert_eq!(status, 501, "{answer}");
    assert_eq!(answer["committed"], false, "{answer}");
    assert!(
        answer["refused"]
            .as_str()
            .is_some_and(|refused| { refused.contains(ALL_NOTES) && refused.contains(CSV) }),
        "the 501 names the view and the construct: {answer}"
    );
}

/// Without `--state`, `run` reading stdin keeps sqlite state in a temporary directory "removed
/// when the run ends", as it prints; a SIGTERM before stdin ends removes it too, and the run
/// exits 143.
#[test]
fn adversary_stdin_run_removes_its_temporary_state_on_sigterm() {
    let mut running = Running::start(&["run", "ess", "--environment", LAPTOP], Stdio::piped());
    let lines = running.stderr.until("state is kept in");
    let line = lines
        .iter()
        .find(|line| line.contains("state is kept in"))
        .expect("the line naming the state");
    let directory = PathBuf::from(
        line.split("state is kept in ")
            .nth(1)
            .and_then(|rest| rest.split(", removed").next())
            .unwrap_or_else(|| panic!("the line names a path: {line}")),
    );
    assert!(directory.is_dir(), "{line}");
    running.signal(rustix::process::Signal::TERM);
    let status = running.exited();
    let left = directory.exists();
    if left {
        let _ = std::fs::remove_dir_all(&directory);
    }
    assert!(
        !left,
        "the temporary state {} is left behind after SIGTERM ({status:?})",
        directory.display()
    );
    assert_eq!(
        status.code(),
        Some(143),
        "SIGTERM ends the run with 143: {:#?}",
        running.stderr.lines()
    );
}

/// How long after the line naming its state each stdin run is signalled, in microseconds: at
/// once, through the open of its store, and after it.
const SIGNAL_DELAYS_MICROS: [u64; 16] = [
    0, 25, 50, 100, 150, 200, 300, 400, 600, 800, 1_000, 1_500, 2_000, 3_000, 5_000, 10_000,
];

/// `run ess` reading stdin without `--state`, read up to the line naming its temporary state,
/// killed and waited on when dropped.
struct StdinRun {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<std::process::ChildStdout>,
    stderr: Option<BufReader<std::process::ChildStderr>>,
    seen: Vec<String>,
    directory: PathBuf,
    _scratch: tempfile::TempDir,
}

impl Drop for StdinRun {
    fn drop(&mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl StdinRun {
    /// Starts the run and returns as soon as it printed the line naming its state: the reading is
    /// on this thread, so no poll stands between the line and the signal.
    fn start() -> Self {
        let scratch = scratch();
        let mut child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
            .current_dir(root())
            .env("TMPDIR", scratch.path())
            .args(["run", "ess", "--environment", LAPTOP])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts");
        let mut stderr = BufReader::new(child.stderr.take().expect("stderr is piped"));
        let stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        let stdin = child.stdin.take();
        let mut seen = Vec::new();
        let directory = loop {
            let mut line = String::new();
            let read = stderr.read_line(&mut line).expect("stderr is read");
            assert!(read > 0, "the run ended before naming its state: {seen:#?}");
            let line = line.trim_end().to_owned();
            let named = line
                .split("state is kept in ")
                .nth(1)
                .and_then(|rest| rest.split(", removed").next())
                .map(PathBuf::from);
            seen.push(line);
            if let Some(directory) = named {
                break directory;
            }
        };
        Self {
            child,
            stdin,
            stdout,
            stderr: Some(stderr),
            seen,
            directory,
            _scratch: scratch,
        }
    }

    /// Sends SIGTERM and waits for the run to exit; its status and every stderr line it wrote.
    fn terminated(&mut self) -> (std::process::ExitStatus, Vec<String>) {
        rustix::process::kill_process(
            rustix::process::Pid::from_child(&self.child),
            rustix::process::Signal::TERM,
        )
        .expect("the signal is sent");
        let mut stderr = self.stderr.take().expect("signalled once");
        let rest = std::thread::spawn(move || {
            let mut rest = String::new();
            let _ = stderr.read_to_string(&mut rest);
            rest
        });
        let deadline = Instant::now() + ANSWER;
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("waited on") {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "the run did not exit within {ANSWER:?} of SIGTERM: {:#?}",
                self.seen
            );
            std::thread::sleep(Duration::from_millis(1));
        };
        let mut lines = self.seen.clone();
        lines.extend(
            rest.join()
                .expect("stderr is drained")
                .lines()
                .map(str::to_owned),
        );
        (status, lines)
    }

    /// The names in the run's temporary state if it is still there, which is then removed; `None`
    /// when the run removed it.
    fn left(&self) -> Option<Vec<String>> {
        let entries = std::fs::read_dir(&self.directory).ok()?;
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let _ = std::fs::remove_dir_all(&self.directory);
        Some(names)
    }
}

/// A stdin run signalled at each of [`SIGNAL_DELAYS_MICROS`] after the line naming its state,
/// while its store may still be opening, removes that state and exits 143 every time.
#[test]
fn a_stdin_run_signalled_while_its_store_opens_leaves_no_state() {
    let mut failed = Vec::new();
    for micros in SIGNAL_DELAYS_MICROS {
        let mut run = StdinRun::start();
        std::thread::sleep(Duration::from_micros(micros));
        let (status, lines) = run.terminated();
        let left = run.left();
        if left.is_some() || status.code() != Some(143) {
            failed.push(format!(
                "signalled {micros} µs after the line: {status:?}, state {} {}: {lines:#?}",
                run.directory.display(),
                left.map_or_else(
                    || "removed".to_owned(),
                    |names| format!("left behind holding {names:?}")
                )
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} signalled runs: {failed:#?}",
        failed.len(),
        SIGNAL_DELAYS_MICROS.len()
    );
}

/// A stdin run that wrote one line and answered it removes its state on SIGTERM and exits 143.
#[test]
fn a_stdin_run_signalled_after_a_write_removes_its_state() {
    let mut run = StdinRun::start();
    let stdin = run.stdin.as_mut().expect("stdin is piped");
    writeln!(
        stdin,
        r#"{{"command": "spindle.deployment.DeclareEnvironment", "input": {{"environment_id": "laptop", "os": "linux", "arch": "x86_64", "provides": [{{"capability": "store.durable", "implementations": ["sqlite"]}}]}}}}"#
    )
    .expect("the line is written");
    stdin.flush().expect("the line is sent");
    let mut answer = String::new();
    run.stdout
        .read_line(&mut answer)
        .expect("the answer is read");
    let answer: Value = serde_json::from_str(&answer).expect("the answer is one JSON line");
    assert_eq!(answer["outcome"], "declared", "{answer}");
    let (status, lines) = run.terminated();
    let left = run.left();
    assert!(
        left.is_none(),
        "the temporary state {} is left behind holding {left:?} after a write and SIGTERM \
         ({status:?}): {lines:#?}",
        run.directory.display()
    );
    assert_eq!(
        status.code(),
        Some(143),
        "SIGTERM ends the run with 143: {lines:#?}"
    );
}

/// Each serving run without `--state` gets a fresh temporary directory, removed on SIGINT as on
/// SIGTERM.
#[test]
fn adversary_temporary_state_is_fresh_per_run_and_removed_on_sigint() {
    let mut seen = Vec::new();
    for _ in 0..2 {
        let (mut running, address) = serve(PARTIAL, &[]);
        let lines = running.stderr.until("state is kept in");
        let line = lines
            .iter()
            .find(|line| line.contains("state is kept in"))
            .expect("the line naming the state")
            .clone();
        let directory = PathBuf::from(
            line.split("state is kept in ")
                .nth(1)
                .and_then(|rest| rest.split(", removed").next())
                .unwrap_or_else(|| panic!("the line names a path: {line}")),
        );
        let (status, answer) = exchange(
            address,
            "POST",
            "/pad/commands/WriteNote",
            Some(r#"{"note_id": "n1", "text": "kept"}"#),
        );
        assert_eq!(status, 202, "a fresh store accepts n1 again: {answer}");
        running.signal(rustix::process::Signal::INT);
        assert_eq!(running.exited().code(), Some(130));
        assert!(!directory.exists(), "{} is removed", directory.display());
        assert!(!seen.contains(&directory), "{} reused", directory.display());
        seen.push(directory);
    }
}

// story:binding-failure-escalates: `escalate` runs, so this case, which pinned its refusal as
// `adversary_escalate_is_refused_even_with_drop_retries`, now pins what the flag does to it.
/// `--drop-retries` drops the retries of `index-note` and keeps the escalation of `audit-note`:
/// the run listens, names `index-note` alone as dropping its retries, and answers a write.
#[test]
fn adversary_escalate_runs_with_drop_retries() {
    let (running, address) = serve(ESCALATE, &["--drop-retries"]);
    let stderr = running.stderr.until("index-note");
    let dropped = stderr
        .iter()
        .filter(|line| line.contains("--drop-retries"))
        .collect::<Vec<_>>();
    assert_eq!(dropped.len(), 1, "{stderr:#?}");
    assert!(
        dropped[0].contains("index-note") && !dropped[0].contains("audit-note"),
        "{dropped:?}"
    );
    let (status, answer) = exchange(
        address,
        "POST",
        "/pad/commands/WriteNote",
        Some(r#"{"note_id": "n1", "text": "kept"}"#),
    );
    assert_eq!(status, 202, "{answer}");
}

/// The console routes answer beside the routes that answer `501`, and a `501` route answers
/// `501` whatever body it is sent.
#[test]
fn adversary_console_routes_answer_beside_501_routes() {
    let state = scratch();
    let file = state.path().join("state");
    let (_running, address) = serve(PARTIAL, &["--state", file.to_str().expect("a UTF-8 path")]);
    let (status, answer) = exchange(address, "POST", "/pad/commands/CopyNote", Some("not json"));
    assert_eq!(status, 501, "{answer}");
    assert!(
        answer["refused"]
            .as_str()
            .is_some_and(|refused| refused.contains(COPY_NOTE)),
        "{answer}"
    );
    assert_eq!(exchange(address, "GET", "/api/model", None).0, 200);
    assert_eq!(
        exchange(address, "GET", "/api/events", None),
        (200, json!({"events": []}))
    );
    assert_eq!(exchange(address, "POST", "/api/reset", None).0, 200);
    assert_eq!(exchange(address, "GET", "/api/reset", None).0, 405);
}

impl StdinRun {
    /// Sends each of `signals` in turn, at once, and waits for the run to exit; its status and
    /// every stderr line it wrote.
    fn signalled(
        &mut self,
        signals: &[rustix::process::Signal],
    ) -> (std::process::ExitStatus, Vec<String>) {
        for signal in signals {
            rustix::process::kill_process(rustix::process::Pid::from_child(&self.child), *signal)
                .expect("the signal is sent");
        }
        let mut stderr = self.stderr.take().expect("signalled once");
        let rest = std::thread::spawn(move || {
            let mut rest = String::new();
            let _ = stderr.read_to_string(&mut rest);
            rest
        });
        let deadline = Instant::now() + ANSWER;
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("waited on") {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "the run did not exit within {ANSWER:?} of {signals:?}: {:#?}",
                self.seen
            );
            std::thread::sleep(Duration::from_millis(1));
        };
        let mut lines = self.seen.clone();
        lines.extend(
            rest.join()
                .expect("stderr is drained")
                .lines()
                .map(str::to_owned),
        );
        (status, lines)
    }

    /// Writes one `DeclareEnvironment` line and reads its answer: the store is open and wrote.
    fn declared(&mut self) {
        let stdin = self.stdin.as_mut().expect("stdin is piped");
        writeln!(
            stdin,
            r#"{{"command": "spindle.deployment.DeclareEnvironment", "input": {{"environment_id": "laptop", "os": "linux", "arch": "x86_64", "provides": [{{"capability": "store.durable", "implementations": ["sqlite"]}}]}}}}"#
        )
        .expect("the line is written");
        stdin.flush().expect("the line is sent");
        let mut answer = String::new();
        self.stdout
            .read_line(&mut answer)
            .expect("the answer is read");
        let answer: Value = serde_json::from_str(&answer).expect("the answer is one JSON line");
        assert_eq!(answer["outcome"], "declared", "{answer}");
    }
}

/// `run --help` says the temporary state of a stdin run is "removed when the run ends", and the
/// run prints the same; a run its terminal hangs up on (SIGHUP, the terminal closed or the SSH
/// session dropped) removes that state too and exits 129.
#[test]
fn a_stdin_run_hung_up_on_removes_its_temporary_state() {
    let mut run = StdinRun::start();
    run.declared();
    let (status, lines) = run.signalled(&[rustix::process::Signal::HUP]);
    let left = run.left();
    assert!(
        left.is_none(),
        "the temporary state {} is left behind holding {left:?} after SIGHUP ({status:?}): \
         {lines:#?}",
        run.directory.display()
    );
    assert_eq!(
        status.code(),
        Some(129),
        "SIGHUP ends the run with 129: {lines:#?}"
    );
}

/// The changelog says SIGINT is handled as SIGTERM: at each of [`SIGNAL_DELAYS_MICROS`] after
/// the line naming its state, a SIGINT removes that state and the run exits 130.
#[test]
fn a_stdin_run_interrupted_while_its_store_opens_leaves_no_state() {
    let mut failed = Vec::new();
    for micros in SIGNAL_DELAYS_MICROS {
        let mut run = StdinRun::start();
        std::thread::sleep(Duration::from_micros(micros));
        let (status, lines) = run.signalled(&[rustix::process::Signal::INT]);
        let left = run.left();
        if left.is_some() || status.code() != Some(130) {
            failed.push(format!(
                "interrupted {micros} µs after the line: {status:?}, left {left:?}: {lines:#?}"
            ));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// SIGTERM and SIGINT sent back to back, at each of [`SIGNAL_DELAYS_MICROS`] after the line
/// naming the state: the run removes it and exits 143 or 130, as for the one signal it handles.
#[test]
fn a_stdin_run_signalled_twice_while_its_store_opens_leaves_no_state() {
    let mut failed = Vec::new();
    for micros in SIGNAL_DELAYS_MICROS {
        let mut run = StdinRun::start();
        std::thread::sleep(Duration::from_micros(micros));
        let (status, lines) =
            run.signalled(&[rustix::process::Signal::TERM, rustix::process::Signal::INT]);
        let left = run.left();
        if left.is_some() || !matches!(status.code(), Some(130 | 143)) {
            failed.push(format!(
                "signalled twice {micros} µs after the line: {status:?}, left {left:?}: \
                 {lines:#?}"
            ));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// A SIGTERM that races the run's own end (stdin closed after one write) at each of
/// [`SIGNAL_DELAYS_MICROS`]: the store closing and the directory removal on the main thread run
/// beside the signal thread's removal, and the state is gone whichever ends the process.
#[test]
fn a_stdin_run_signalled_as_its_stdin_ends_leaves_no_state() {
    let mut failed = Vec::new();
    for micros in SIGNAL_DELAYS_MICROS {
        let mut run = StdinRun::start();
        run.declared();
        drop(run.stdin.take());
        std::thread::sleep(Duration::from_micros(micros));
        let (status, lines) = run.signalled(&[rustix::process::Signal::TERM]);
        let left = run.left();
        if left.is_some() || !matches!(status.code(), Some(0 | 143)) {
            failed.push(format!(
                "signalled {micros} µs after stdin ended: {status:?}, left {left:?}: {lines:#?}"
            ));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
