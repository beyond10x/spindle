//! One deadline per control test, made at its start, and every wait of `control.rs` and
//! `adversary_control.rs` read through it: a connect, a read, a pause between two polls. Each
//! test's own assertion then fires, naming its step, before nextest kills the test at 60 s
//! (`.config/nextest.toml`), and `no_control_test_waits_past_the_kill` holds that bound.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long one control test may wait in all, counted from its start.
pub const BUDGET: Duration = Duration::from_secs(45);
/// How long one wait for the control process or an instance to come up may take.
pub const STARTUP: Duration = Duration::from_secs(25);
/// How long one request may take.
pub const ANSWER: Duration = Duration::from_secs(10);
/// The pause between two polls.
pub const POLL: Duration = Duration::from_millis(20);
/// How long a step whose time ran out may take to read the states it names.
pub const DIAGNOSIS: Duration = Duration::from_secs(2);
/// The most instances a control test's placement holds.
pub const INSTANCES: u32 = 2;
/// How long dropping a deployment may take: the process launcher's grace between `SIGTERM` and
/// `SIGKILL` (five seconds), once per instance, one after another.
pub const TEARDOWN: Duration = Duration::from_secs(10);
/// The most one test can run past its deadline: the last pause, the diagnosis of the step that
/// failed, and the teardown of its deployment.
pub const OVERSHOOT: Duration = POLL.saturating_add(DIAGNOSIS).saturating_add(TEARDOWN);

/// The instant a test, or one step of it, stops waiting.
#[derive(Debug, Clone, Copy)]
pub struct Deadline {
    started: Instant,
    at: Instant,
}

impl Deadline {
    /// A test's deadline: [`BUDGET`] from now.
    pub fn start() -> Self {
        Self::after(BUDGET)
    }

    /// A deadline `budget` from now.
    pub fn after(budget: Duration) -> Self {
        let started = Instant::now();
        Self {
            started,
            at: started + budget,
        }
    }

    /// One step's deadline: `bound` from now, never later than this one.
    pub fn step(&self, bound: Duration) -> Self {
        Self {
            started: self.started,
            at: self.at.min(Instant::now() + bound),
        }
    }

    /// The time left, `None` once there is none.
    pub fn left(&self) -> Option<Duration> {
        Some(self.at.saturating_duration_since(Instant::now())).filter(|left| !left.is_zero())
    }

    /// Whether the time is out.
    pub fn passed(&self) -> bool {
        self.left().is_none()
    }

    /// The time since the test's deadline was made.
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Pauses [`POLL`], or what is left of it.
    pub fn pause(&self) {
        if let Some(left) = self.left() {
            std::thread::sleep(left.min(POLL));
        }
    }
}

/// A timed-out error naming `what`.
fn out_of_time(what: &str) -> std::io::Error {
    std::io::Error::new(ErrorKind::TimedOut, format!("{what}: no time left"))
}

/// A connection to `address`, made within `deadline`.
pub fn connect(address: SocketAddr, deadline: &Deadline) -> std::io::Result<TcpStream> {
    let left = deadline.left().ok_or_else(|| out_of_time("connecting"))?;
    TcpStream::connect_timeout(&address, left)
}

/// Whether `raw` is a whole HTTP answer: its head and as much body as its `Content-Length` names,
/// or a chunked body up to its last chunk.
fn complete(raw: &[u8]) -> bool {
    let text = String::from_utf8_lossy(raw);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let head = head.to_ascii_lowercase();
    let header = |name: &str| {
        head.lines()
            .find_map(|line| line.strip_prefix(name).map(|value| value.trim().to_owned()))
    };
    if header("transfer-encoding:").is_some_and(|coding| coding.contains("chunked")) {
        return body.starts_with("0\r\n\r\n") || body.ends_with("\r\n0\r\n\r\n");
    }
    header("content-length:")
        .and_then(|length| length.parse::<usize>().ok())
        .is_some_and(|length| body.len() >= length)
}

/// Sends `raw` to `address` and reads the answer to its end, within [`ANSWER`] and `deadline`:
/// every read's timeout is the time left. A connection reset after a whole answer arrived
/// ([`complete`]) ends it: a server that refuses a request before reading its body may close on
/// unread bytes. A reset before that fails the exchange.
pub fn exchange(address: SocketAddr, raw: &[u8], deadline: &Deadline) -> std::io::Result<Vec<u8>> {
    let within = deadline.step(ANSWER);
    let mut stream = connect(address, &within)?;
    stream.write_all(raw)?;
    let mut answer = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        let left = within.left().ok_or_else(|| out_of_time("reading"))?;
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut buffer) {
            Ok(0) => return Ok(answer),
            Ok(read) => answer.extend_from_slice(&buffer[..read]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if error.kind() == ErrorKind::ConnectionReset && complete(&answer) => {
                return Ok(answer);
            }
            Err(error) => return Err(error),
        }
    }
}

/// Connects to the Unix socket `path` and sends `bytes`, within `deadline`. The standard library
/// has no Unix connect with a timeout, so the connect runs on a thread of its own and is waited
/// for no longer than the time left; the write's timeout is the time left after it.
pub fn send_unix(path: &Path, bytes: &[u8], deadline: &Deadline) -> std::io::Result<UnixStream> {
    let left = deadline.left().ok_or_else(|| out_of_time("connecting"))?;
    let (connected, connecting) = std::sync::mpsc::channel();
    let target = path.to_path_buf();
    std::thread::spawn(move || {
        let _ = connected.send(UnixStream::connect(target));
    });
    let mut stream = connecting
        .recv_timeout(left)
        .map_err(|_| out_of_time("connecting"))??;
    let left = deadline.left().ok_or_else(|| out_of_time("writing"))?;
    stream.set_write_timeout(Some(left))?;
    stream.write_all(bytes)?;
    Ok(stream)
}

/// An open connection read line by line, each read no longer than the time left.
pub struct Lines {
    reader: BufReader<TcpStream>,
    partial: String,
}

impl Lines {
    /// Connects to `address` within `deadline` and sends `raw`.
    pub fn open(address: SocketAddr, raw: &[u8], deadline: &Deadline) -> std::io::Result<Self> {
        let mut stream = connect(address, deadline)?;
        stream.write_all(raw)?;
        Ok(Self {
            reader: BufReader::new(stream),
            partial: String::new(),
        })
    }

    /// The next whole line, without its line ending; `None` when the connection ended or
    /// `deadline` passed first.
    pub fn next(&mut self, deadline: &Deadline) -> Option<String> {
        loop {
            let left = deadline.left()?;
            self.reader
                .get_ref()
                .set_read_timeout(Some(left.min(Duration::from_millis(100))))
                .ok()?;
            match self.reader.read_line(&mut self.partial) {
                Ok(0) => return None,
                Ok(_) if self.partial.ends_with('\n') => {
                    let line = self.partial.trim_end_matches(['\r', '\n']).to_owned();
                    self.partial.clear();
                    return Some(line);
                }
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) => {}
                Err(error) => panic!("reading a line: {error}"),
            }
        }
    }
}

/// The time nextest gives a test before it kills it: `slow-timeout`'s period times its
/// `terminate-after`, as `.config/nextest.toml` sets them for the default profile.
fn the_kill() -> Duration {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.config/nextest.toml");
    let text = std::fs::read_to_string(&path).expect("the nextest configuration is read");
    let config: toml::Table = toml::from_str(&text).expect("the nextest configuration parses");
    let slow = &config["profile"]["default"]["slow-timeout"];
    let period = slow["period"]
        .as_str()
        .and_then(|period| period.strip_suffix('s'))
        .and_then(|seconds| seconds.parse::<u64>().ok())
        .expect("a period in whole seconds");
    let after = slow["terminate-after"]
        .as_integer()
        .and_then(|after| u64::try_from(after).ok())
        .expect("a terminate-after count");
    Duration::from_secs(period * after)
}

/// The grace the process launcher the control process uses gives an instance between `SIGTERM`
/// and `SIGKILL`, read from the launcher itself (its `Debug` names it).
fn the_grace() -> Duration {
    let launcher = format!("{:?}", spindle_target::ProcessLauncher::new("consoles"));
    let grace = launcher
        .split_once("grace: ")
        .and_then(|(_, rest)| rest.split_once([',', ' ', '}']))
        .map(|(grace, _)| grace)
        .unwrap_or_else(|| panic!("no grace in {launcher}"));
    if let Some(millis) = grace.strip_suffix("ms") {
        Duration::from_millis(millis.parse().expect("a grace in milliseconds"))
    } else {
        let seconds = grace.strip_suffix('s').expect("a grace in seconds");
        Duration::from_secs_f64(seconds.parse().expect("a grace in seconds"))
    }
}

/// What a control test may not do outside this module: each one waits without reading the
/// test's deadline.
const UNBOUNDED: [&str; 16] = [
    "Instant::now()",
    "set_read_timeout",
    "TcpStream::connect",
    "thread::sleep",
    "read_to_string(&mut",
    "read_to_end",
    "UnixStream::connect",
    "sleep(",
    ".recv()",
    "recv_timeout(",
    ".join()",
    ".wait(",
    "read_line(",
    "read_exact(",
    ".accept()",
    ".incoming()",
];

#[test]
fn no_control_test_waits_past_the_kill() {
    let kill = the_kill();
    assert!(
        BUDGET + OVERSHOOT < kill,
        "a test's budget {BUDGET:?} and its largest overshoot {OVERSHOOT:?} reach nextest's kill \
         at {kill:?}"
    );
    assert!(STARTUP <= BUDGET && ANSWER <= STARTUP && DIAGNOSIS <= ANSWER);
    let grace = the_grace();
    assert_eq!(
        TEARDOWN,
        grace * INSTANCES,
        "the teardown counts the launcher's grace {grace:?} once for each of {INSTANCES} instances"
    );
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spindle-control");
    for file in ["control.rs", "adversary_control.rs"] {
        let source = std::fs::read_to_string(tests.join(file)).expect("the test file is read");
        let placed = source.matches("[[instances]]").count();
        assert!(
            placed <= INSTANCES as usize,
            "{file} places {placed} instances; the teardown counts {INSTANCES}"
        );
        let waits = source
            .lines()
            .enumerate()
            .filter(|(_, line)| UNBOUNDED.iter().any(|unbounded| line.contains(unbounded)))
            .map(|(index, line)| format!("{file}:{}: {}", index + 1, line.trim()))
            .collect::<Vec<_>>();
        assert!(
            waits.is_empty(),
            "these lines wait without reading the test's deadline:\n{}",
            waits.join("\n")
        );
    }
}

/// A server on loopback that answers each of `answers`, one per connection, without reading the
/// request, waits a moment so the answer is read, and closes on the unread request: the close
/// resets the connection.
fn resetting(answers: &'static [&'static str]) -> SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let address = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        for answer in answers {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            std::thread::sleep(Duration::from_millis(100));
            let _ = stream.write_all(answer.as_bytes());
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    address
}

#[test]
fn a_reset_before_the_answer_is_complete_fails_the_exchange() {
    let address = resetting(&[
        "HTTP/1.1 403 Forbidden\r\nContent-Length: 20\r\n\r\nnot ",
        "HTTP/1.1 403 Forbidden\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nnot \r\n",
        "HTTP/1.1 403 Forbidden\r\nContent-Length: 4\r\n\r\nnot ",
        "HTTP/1.1 403 Forbidden\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nnot \r\n0\r\n\r\n",
    ]);
    let request = b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\n\r\nbody";
    for truncated in ["by its length", "by its chunks"] {
        let read = exchange(address, request, &Deadline::after(ANSWER));
        assert!(
            read.is_err(),
            "an answer cut short {truncated} and reset was taken whole: {:?}",
            read.map(|raw| String::from_utf8_lossy(&raw).into_owned())
        );
    }
    for whole in ["by its length", "by its chunks"] {
        let read = exchange(address, request, &Deadline::after(ANSWER));
        assert!(
            read.is_ok(),
            "an answer whole {whole} and then reset was refused: {read:?}"
        );
    }
}
