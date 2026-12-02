//! `run --component` keeps its state across runs with `--state` and, after a restart, delivers
//! every event its store committed whose `at_least_once` envelopes were not acknowledged
//! (`story:committed-events-survive-restart`).
//!
//! The fixture `tests/fixtures/restart` has `desk`, reached over the network, which files a
//! `Report` and publishes `ReportFiled`, and `archive`, which only the bindings `keep-copy`
//! (`at_least_once`) and `note-copy` (`at_most_once`) reach. A command "ran" is counted from the
//! `{"ran", "cause", "outcome"}` lines `archive` prints, over all its runs.
//!
//! Every child is held by a [`Running`] that kills it when dropped; every wait is bounded by one
//! deadline per case, [`WITHIN`], below the runner's kill. No case waits to see that something did
//! not happen: the replay settles before `desk` reads ready.
//!
//! Every ingress a case gives a child is a listener the case binds and hands over ([`Ingress`],
//! `SPINDLE_INGRESS_FD`), so no port is picked and let go for another test to take.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use spindle_telemetry::FrameReader;

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// The one deadline of a case: every start, link, answer and end it waits for.
const WITHIN: Duration = Duration::from_secs(30);
const _: () = assert!(
    WITHIN.as_secs() < KILL.as_secs(),
    "each case waits under one deadline, below the runner's kill"
);

const RESTART: &str = "crates/spindle-cli/tests/fixtures/restart";
const NOTES: &str = "crates/spindle-control/tests/fixtures/notes";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const LAPTOP: &str = "examples/environments/laptop.toml";
const TOKEN: &str = "split-restart-token";
/// The counter of `desk`'s telemetry recorded once `FileReport` committed, before its envelopes
/// are flushed.
const FILED: &str = "command.restart.desk.FileReport.filed";
pub(crate) const KEEP_COPY: &str = "restart.archive.KeepCopy";
pub(crate) const NOTE_COPY: &str = "restart.archive.NoteCopy";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// What is left of `deadline`, failing the case naming `what` once it has passed.
fn left(deadline: Instant, what: &str) -> Duration {
    let left = deadline.saturating_duration_since(Instant::now());
    assert!(!left.is_zero(), "{what}: the case's deadline passed");
    left
}

/// A running `b10x-spindle`, killed and reaped when dropped; every stdout line is kept in order,
/// and stderr as one text.
pub(crate) struct Running {
    child: Child,
    first: mpsc::Receiver<String>,
    lines: Arc<Mutex<Vec<String>>>,
    stderr: Arc<Mutex<String>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    fn start(mut command: Command) -> Self {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts");
        let stdout = child.stdout.take().expect("piped");
        let mut stderr = child.stderr.take().expect("piped");
        let (sender, first) = mpsc::channel();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&lines);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { return };
                kept.lock().expect("the lines").push(line.clone());
                let _ = sender.send(line);
            }
        });
        let text = Arc::new(Mutex::new(String::new()));
        let kept = Arc::clone(&text);
        std::thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = stderr.read(&mut buffer) {
                if read == 0 {
                    return;
                }
                kept.lock()
                    .expect("stderr")
                    .push_str(&String::from_utf8_lossy(&buffer[..read]));
            }
        });
        Self {
            child,
            first,
            lines,
            stderr: text,
        }
    }

    /// Starts `command` serving its ingress on `ingress`, handed over as the process launcher
    /// hands one: its address in `SPINDLE_SETTING_INGRESS`, its descriptor in
    /// `SPINDLE_INGRESS_FD`. The descriptor is inheritable only while this child is spawned.
    fn serving(mut command: Command, ingress: &Ingress) -> Self {
        command
            .env("SPINDLE_SETTING_INGRESS", ingress.address().to_string())
            .env(
                spindle_target::ENV_INGRESS_FD,
                ingress.0.as_raw_fd().to_string(),
            );
        rustix::io::fcntl_setfd(&ingress.0, rustix::io::FdFlags::empty())
            .expect("the ingress is inheritable");
        let running = Self::start(command);
        rustix::io::fcntl_setfd(&ingress.0, rustix::io::FdFlags::CLOEXEC)
            .expect("the ingress is close-on-exec again");
        running
    }

    fn out(&self) -> String {
        self.lines.lock().expect("the lines").join("\n")
    }

    pub(crate) fn err(&self) -> String {
        self.stderr.lock().expect("stderr").clone()
    }

    /// The address its first stdout line, `{"component", "listening", "peers"}`, names.
    fn listening(&self, deadline: Instant) -> SocketAddr {
        let line = self
            .first
            .recv_timeout(left(deadline, "the listening line"))
            .unwrap_or_else(|error| panic!("no listening line ({error}); stderr:\n{}", self.err()));
        let line: Value =
            serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?}: {error}"));
        line["listening"]
            .as_str()
            .and_then(|address| address.parse().ok())
            .unwrap_or_else(|| panic!("no address in {line}"))
    }

    /// How many times it printed that `command` ran.
    fn ran(&self, command: &str) -> usize {
        self.lines
            .lock()
            .expect("the lines")
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|line| line["ran"] == json!(command))
            .count()
    }

    fn signal(&self, signal: rustix::process::Signal) {
        rustix::process::kill_process(rustix::process::Pid::from_child(&self.child), signal)
            .expect("the signal is sent");
    }

    /// SIGKILLs it and reaps it, so its state is free for the next run.
    fn crash(&mut self) {
        self.signal(rustix::process::Signal::KILL);
        let _ = self.child.wait();
    }

    /// Its exit code, which must come before `deadline`.
    fn ended(&mut self, deadline: Instant) -> Option<i32> {
        loop {
            if let Some(status) = self.child.try_wait().expect("observable") {
                // Let the readers take what is left.
                std::thread::sleep(Duration::from_millis(50));
                return status.code();
            }
            assert!(
                Instant::now() < deadline,
                "it did not end; stdout:\n{}\nstderr:\n{}",
                self.out(),
                self.err()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// How many times `command` ran in all of `runs`.
pub(crate) fn ran(runs: &[&Running], command: &str) -> usize {
    runs.iter().map(|run| run.ran(command)).sum()
}

/// Waits until `command` ran `count` times in all of `runs`.
pub(crate) fn ran_at_least(runs: &[&Running], command: &str, count: usize, deadline: Instant) {
    while ran(runs, command) < count {
        assert!(
            Instant::now() < deadline,
            "{command} ran {} times, not {count}; archive:\n{}",
            ran(runs, command),
            runs.iter()
                .map(|run| format!("{}\n{}", run.out(), run.err()))
                .collect::<Vec<_>>()
                .join("\n--\n")
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `b10x-spindle <arguments>` from the workspace root, every `SPINDLE_` variable of this process
/// removed and `variables` set.
fn spindle(arguments: &[&str], variables: &[(String, String)]) -> Command {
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

/// A listener on `127.0.0.1` at a port the system chose, for a child to serve its ingress on. The
/// case holds it and hands it over ([`Running::serving`]) rather than its port, so no other test
/// is given the port between the pick and the child's serving.
pub(crate) struct Ingress(TcpListener);

impl Ingress {
    fn bind() -> Self {
        Self(TcpListener::bind("127.0.0.1:0").expect("a loopback listener"))
    }

    fn address(&self) -> SocketAddr {
        self.0.local_addr().expect("bound")
    }
}

/// `laptop-processes.toml` with `store.durable` bound to `durable` alone, written into
/// `directory`; its path.
pub(crate) fn processes_with(directory: &Path, durable: &str) -> String {
    let base = std::fs::read_to_string(root().join(PROCESSES)).expect("the environment");
    let text = base
        .lines()
        .map(|line| {
            if line.starts_with("\"store.durable\"") {
                format!("\"store.durable\" = [\"{durable}\"]")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let path = directory.join(format!("processes-{durable}.toml"));
    std::fs::write(&path, text + "\n").expect("the environment is written");
    path.to_str().expect("UTF-8").to_owned()
}

/// How one case starts its components: the environment and the settings of both, and the state
/// directory each keeps, where it keeps one.
pub(crate) struct Split<'a> {
    pub(crate) environment: &'a str,
    pub(crate) settings: Vec<(String, String)>,
    pub(crate) desk_state: Option<&'a Path>,
    pub(crate) archive_state: Option<&'a Path>,
}

impl Split<'_> {
    fn command(
        &self,
        component: &str,
        state: Option<&Path>,
        mut variables: Vec<(String, String)>,
    ) -> Command {
        let mut arguments = vec![
            "run".to_owned(),
            RESTART.to_owned(),
            "--environment".to_owned(),
            self.environment.to_owned(),
            "--component".to_owned(),
            component.to_owned(),
            "--listen".to_owned(),
            "127.0.0.1:0".to_owned(),
            "--link-within".to_owned(),
            "5".to_owned(),
        ];
        if let Some(state) = state {
            arguments.extend(["--state".to_owned(), state.display().to_string()]);
        }
        variables.extend(self.settings.iter().cloned());
        spindle(
            &arguments.iter().map(String::as_str).collect::<Vec<_>>(),
            &variables,
        )
    }

    /// `archive`, listening: it and its link address.
    fn archive(&self, deadline: Instant) -> (Running, SocketAddr) {
        let archive = Running::start(self.command("archive", self.archive_state, Vec::new()));
        let address = archive.listening(deadline);
        (archive, address)
    }

    /// `desk`, linked to `archive` at `archive` and serving its ingress on `ingress`, sending its
    /// telemetry to `telemetry` every 20 ms where given; it, once it reads ready.
    fn desk(
        &self,
        archive: SocketAddr,
        ingress: &Ingress,
        telemetry: Option<&Path>,
        deadline: Instant,
    ) -> Running {
        let mut variables = vec![
            ("SPINDLE_PEER_ARCHIVE".to_owned(), archive.to_string()),
            ("SPINDLE_SETTING_INGRESS_TOKEN".to_owned(), TOKEN.to_owned()),
        ];
        if let Some(socket) = telemetry {
            variables.extend([
                (
                    "SPINDLE_TELEMETRY".to_owned(),
                    format!("unix:{}", socket.display()),
                ),
                ("SPINDLE_INSTANCE_ID".to_owned(), "desk-0".to_owned()),
                ("SPINDLE_TELEMETRY_PERIOD_MS".to_owned(), "20".to_owned()),
            ]);
        }
        let desk = Running::serving(self.command("desk", self.desk_state, variables), ingress);
        ready(&desk, ingress.address(), deadline);
        desk
    }
}

/// Writes `method path` with `body` and the token to `address`; the open connection.
fn send(address: SocketAddr, (method, path): (&str, &str), body: Option<&Value>) -> TcpStream {
    let mut stream = TcpStream::connect(address).expect("the ingress takes a connection");
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Connection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    stream
}

/// The status `stream` answers before it closes, read before `deadline`.
fn status(mut stream: TcpStream, deadline: Instant) -> (u16, String) {
    stream
        .set_read_timeout(Some(left(deadline, "an answer")))
        .expect("a read timeout");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    let status = answer
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    (status, answer)
}

/// Waits until `desk`'s ingress at `ingress` answers `GET /__spindle/ready` `200`.
fn ready(desk: &Running, ingress: SocketAddr, deadline: Instant) {
    loop {
        if TcpStream::connect(ingress).is_ok() {
            let (code, _) = status(send(ingress, ("GET", "/__spindle/ready"), None), deadline);
            if code == 200 {
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "desk never read ready; stdout:\n{}\nstderr:\n{}",
            desk.out(),
            desk.err()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The method and path of `FileReport` for `report_id`.
fn file_route(report_id: &str) -> (String, String, Value) {
    let ir = spindle_spec::load(&root().join(RESTART))
        .expect("the fixture compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &["desk".to_owned()], None)
        .expect("desk's surface is routed");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "restart.desk.FileReport")
        .expect("a route for FileReport");
    let input = json!({"report_id": report_id, "title": "quarterly"});
    let path = route
        .variables()
        .iter()
        .fold(route.path.clone(), |path, variable| {
            path.replace(
                &format!("{{{}}}", variable.field),
                input[variable.field.as_str()].as_str().unwrap_or_default(),
            )
        });
    (route.method.as_str().to_uppercase(), path, input)
}

/// Sends `FileReport` for `report_id` to `ingress`; the open connection.
fn file(ingress: SocketAddr, report_id: &str) -> TcpStream {
    let (method, path, input) = file_route(report_id);
    send(ingress, (&method, &path), Some(&input))
}

/// Files `report_id` at `ingress` and asserts it is answered `2xx`.
fn filed(ingress: SocketAddr, report_id: &str, deadline: Instant) {
    let (code, answer) = status(file(ingress, report_id), deadline);
    assert!(
        (200..300).contains(&code),
        "FileReport {report_id}: {answer}"
    );
}

/// A telemetry collector on a Unix socket in `directory`: the path a child in the workspace root
/// reaches it at, and every frame any child sends. Both ends name it relative to their working
/// directory, the test the crate's and the child the workspace's, so it fits `sun_path` however
/// deep the tree lies.
fn collector(
    directory: &Path,
    deadline: Instant,
) -> (PathBuf, mpsc::Receiver<spindle_telemetry::Frame>) {
    let inside = directory
        .canonicalize()
        .expect("the directory")
        .strip_prefix(root())
        .expect("the target directory is in the workspace")
        .join("t.sock");
    let listener =
        UnixListener::bind(Path::new("../..").join(&inside)).expect("the collector listens");
    listener
        .set_nonblocking(true)
        .expect("a non-blocking collector");
    let (sender, frames) = mpsc::channel();
    std::thread::spawn(move || {
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((stream, _)) => {
                    let sender = sender.clone();
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(WITHIN));
                    std::thread::spawn(move || {
                        let mut frames = FrameReader::new(BufReader::new(stream));
                        while let Ok(Some(frame)) = frames.next_frame() {
                            if sender.send(frame).is_err() {
                                return;
                            }
                        }
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    });
    (inside, frames)
}

/// The case's "sent but not run" step, then the restart: `archive` and `desk` linked, `archive`
/// stopped with SIGSTOP, one `FileReport` sent to `desk`, which counts it executed in a telemetry
/// frame before it flushes its envelopes; both SIGKILLed, then started again as `split` says, and
/// `desk` reads ready. The archives of both runs, the restarted desk and its ingress.
pub(crate) fn sent_but_not_run(
    split: &Split<'_>,
    directory: &Path,
    deadline: Instant,
) -> (Vec<Running>, Running, SocketAddr) {
    sent_but_not_run_holding(split, directory, deadline, || None::<()>)
}

/// [`sent_but_not_run`], with `hold` called once desk reads ready, before the `FileReport` is
/// sent: what it answers is held until [`HELD`] after desk's restart began, then dropped.
pub(crate) fn sent_but_not_run_holding<H: Send + 'static>(
    split: &Split<'_>,
    directory: &Path,
    deadline: Instant,
    hold: impl FnOnce() -> Option<H>,
) -> (Vec<Running>, Running, SocketAddr) {
    let (socket, frames) = collector(directory, deadline);
    let (mut archive, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let mut desk = split.desk(address, &ingress, Some(&socket), deadline);
    let held = hold();
    archive.signal(rustix::process::Signal::STOP);
    let _unanswered = file(ingress.address(), "r-1");
    loop {
        let frame = frames
            .recv_timeout(left(deadline, "desk's frame counting FileReport"))
            .unwrap_or_else(|error| {
                panic!("no frame counted {FILED} ({error}); desk:\n{}", desk.err())
            });
        if frame
            .counters
            .iter()
            .any(|counter| counter.name == FILED && counter.value > 0)
        {
            break;
        }
    }
    desk.crash();
    archive.crash();
    assert_eq!(archive.ran(KEEP_COPY), 0, "the stopped archive ran nothing");
    let (restarted, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    if let Some(held) = held {
        std::thread::spawn(move || {
            std::thread::sleep(HELD);
            drop(held);
        });
    }
    let desk = split.desk(address, &ingress, None, deadline);
    (vec![archive, restarted], desk, ingress.address())
}

/// How long [`sent_but_not_run_holding`] holds what its `hold` answered once desk's restart
/// began: longer than a restarted desk takes to read its log.
const HELD: Duration = Duration::from_secs(1);

/// `desk` and `archive` with a state directory each, on `laptop-processes.toml`.
fn kept<'a>(desk: &'a Path, archive: &'a Path) -> Split<'a> {
    Split {
        environment: PROCESSES,
        settings: Vec::new(),
        desk_state: Some(desk),
        archive_state: Some(archive),
    }
}

/// Acceptance: an `at_least_once` envelope committed and sent, but not run before both processes
/// crashed, is delivered once the sender restarts on its state.
#[test]
fn an_unsent_event_is_delivered_after_restart() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let (archives, _desk, _) = sent_but_not_run(
        &kept(&desk_state, &archive_state),
        directory.path(),
        deadline,
    );
    let runs = archives.iter().collect::<Vec<_>>();
    ran_at_least(&runs, KEEP_COPY, 1, deadline);
    assert_eq!(ran(&runs, KEEP_COPY), 1, "KeepCopy ran once in all");
}

/// Acceptance (D2): an `at_most_once` envelope committed and not run before the crash is not sent
/// after the restart; the archive runs `NoteCopy` only for a report filed after it.
#[test]
fn an_unsent_at_most_once_event_is_not_sent_after_restart() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let (archives, _desk, ingress) = sent_but_not_run(
        &kept(&desk_state, &archive_state),
        directory.path(),
        deadline,
    );
    let runs = archives.iter().collect::<Vec<_>>();
    ran_at_least(&runs, KEEP_COPY, 1, deadline);
    assert_eq!(ran(&runs, NOTE_COPY), 0, "NoteCopy ran zero times in all");
    filed(ingress, "r-2", deadline);
    ran_at_least(&runs, NOTE_COPY, 1, deadline);
    assert_eq!(ran(&runs, NOTE_COPY), 1, "NoteCopy ran for r-2 only");
}

/// Acceptance (D3, D5): an event whose envelopes were acknowledged before `desk` was SIGKILLed is
/// not sent again: `archive` exits 1 naming `desk`, both restart, and a second report runs each
/// bound command once more, twice in all.
#[test]
fn an_acknowledged_event_is_not_sent_again() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let split = kept(&desk_state, &archive_state);
    let (mut first, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let mut desk = split.desk(address, &ingress, None, deadline);
    filed(ingress.address(), "r-1", deadline);
    desk.crash();
    assert_eq!(
        first.ended(deadline),
        Some(1),
        "archive exits 1 once desk is gone"
    );
    assert!(
        first.err().contains("desk"),
        "archive names desk: {}",
        first.err()
    );

    let (second, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let _desk = split.desk(address, &ingress, None, deadline);
    filed(ingress.address(), "r-2", deadline);
    let runs = [&first, &second];
    ran_at_least(&runs, NOTE_COPY, 2, deadline);
    ran_at_least(&runs, KEEP_COPY, 2, deadline);
    assert_eq!(ran(&runs, KEEP_COPY), 2, "KeepCopy ran once per report");
    assert_eq!(ran(&runs, NOTE_COPY), 2, "NoteCopy ran once per report");
    // A KeepCopy of r-1 sent again would meet its copy kept and be refused, printed on stderr
    // before r-2's lines: it was not sent again.
    for run in runs {
        assert!(
            !run.err().contains(KEEP_COPY),
            "KeepCopy was not sent again:\n{}",
            run.err()
        );
    }
}

/// Acceptance (D4): a store a served run wrote, which holds no delivery cursor, replays nothing
/// when `desk` first runs on it alone: its first start saves the head.
#[test]
fn a_state_without_a_cursor_replays_nothing() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let served = Running::start(spindle(
        &[
            "run",
            RESTART,
            "--environment",
            LAPTOP,
            "--state",
            desk_state.to_str().expect("UTF-8"),
        ],
        &[],
    ));
    let address = served.listening(deadline);
    filed(address, "r-1", deadline);
    drop(served);

    let split = kept(&desk_state, &archive_state);
    let (archive, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let _desk = split.desk(address, &ingress, None, deadline);
    assert_eq!(
        archive.ran(KEEP_COPY),
        0,
        "KeepCopy ran zero times in the split run"
    );
    filed(ingress.address(), "r-2", deadline);
    ran_at_least(&[&archive], KEEP_COPY, 1, deadline);
    assert_eq!(archive.ran(KEEP_COPY), 1, "only r-2 was copied");
}

/// The port of an ingress a case gives a child is held by the case: a bind at it, as another
/// test's pick would make, is refused.
#[test]
fn an_ingress_port_is_held_by_the_case() {
    let ingress = Ingress::bind();
    let taken = TcpListener::bind(ingress.address());
    assert_eq!(
        taken.as_ref().err().map(std::io::Error::kind),
        Some(std::io::ErrorKind::AddrInUse),
        "{} is held: {taken:?}",
        ingress.address()
    );
}

/// Acceptance (D1): `--state` is taken with `--component`. `archive`, with no `desk` running,
/// prints its listening line, keeps `<dir>/archive.sqlite` and exits 1 naming `desk` once its link
/// bound runs out.
#[test]
fn state_is_taken_with_component() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let state = directory.path().join("archive");
    let mut archive = Running::start(spindle(
        &[
            "run",
            RESTART,
            "--environment",
            PROCESSES,
            "--component",
            "archive",
            "--listen",
            "127.0.0.1:0",
            "--state",
            state.to_str().expect("UTF-8"),
            "--link-within",
            "1",
        ],
        &[],
    ));
    archive.listening(deadline);
    assert_eq!(
        archive.ended(deadline),
        Some(1),
        "stderr:\n{}",
        archive.err()
    );
    assert!(
        archive.err().contains("desk"),
        "names desk: {}",
        archive.err()
    );
    assert!(
        state.join("archive.sqlite").is_file(),
        "the state is kept in {}",
        state.display()
    );
}

/// Acceptance (D1): a second `run --component desk --state <dir>` on a directory a running one
/// holds exits 1 naming the directory.
#[test]
fn a_held_state_directory_is_refused_with_component() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let state = directory.path().join("desk");
    let ingress = Ingress::bind();
    let split = Split {
        environment: PROCESSES,
        settings: vec![
            ("SPINDLE_PEER_ARCHIVE".to_owned(), "127.0.0.1:9".to_owned()),
            (
                "SPINDLE_SETTING_INGRESS".to_owned(),
                ingress.address().to_string(),
            ),
            ("SPINDLE_SETTING_INGRESS_TOKEN".to_owned(), TOKEN.to_owned()),
        ],
        desk_state: Some(&state),
        archive_state: None,
    };
    let holder = Running::serving(split.command("desk", Some(&state), Vec::new()), &ingress);
    holder.listening(deadline);
    let mut second = Running::start(split.command("desk", Some(&state), Vec::new()));
    assert_eq!(second.ended(deadline), Some(1), "stderr:\n{}", second.err());
    assert!(
        second.err().contains(state.to_str().expect("UTF-8")),
        "names the directory: {}",
        second.err()
    );
    assert!(
        !second.out().contains("listening"),
        "nothing listened: {}",
        second.out()
    );
}

/// Acceptance (D1): `--state` with `--component` where `store.durable` is bound to `memory` exits
/// 1 before it listens, naming `--state`.
#[test]
fn state_with_component_needs_sqlite() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment = processes_with(directory.path(), "memory");
    let state = directory.path().join("pad");
    let ingress = Ingress::bind();
    let mut pad = Running::serving(
        spindle(
            &[
                "run",
                NOTES,
                "--environment",
                &environment,
                "--component",
                "pad",
                "--listen",
                "127.0.0.1:0",
                "--state",
                state.to_str().expect("UTF-8"),
            ],
            &[
                ("SPINDLE_PEER_SHELF".to_owned(), "127.0.0.1:9".to_owned()),
                ("SPINDLE_SETTING_INGRESS_TOKEN".to_owned(), TOKEN.to_owned()),
            ],
        ),
        &ingress,
    );
    assert_eq!(pad.ended(deadline), Some(1), "stderr:\n{}", pad.err());
    assert!(
        pad.err().contains("--state"),
        "names --state: {}",
        pad.err()
    );
    assert!(
        pad.err().contains("memory"),
        "names the binding: {}",
        pad.err()
    );
    assert!(
        !pad.out().contains("listening"),
        "nothing listened: {}",
        pad.out()
    );
}

mod adversary_w54_u3;
