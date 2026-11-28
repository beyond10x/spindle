//! One deadline per control test, made at its start, and every wait of `control.rs` and
//! `adversary_control.rs` read through it: a connect, a read, a pause between two polls. Each
//! test's own assertion then fires, naming its step, before nextest kills the test at 60 s
//! (`.config/nextest.toml`), and `no_control_test_waits_past_the_kill` holds that bound.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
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
/// How long dropping a deployment of two instances may take: the process launcher's five-second
/// grace between `SIGTERM` and `SIGKILL`, once per instance.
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

/// Sends `raw` to `address` and reads the answer to its end, within [`ANSWER`] and `deadline`:
/// every read's timeout is the time left. A connection reset after part of an answer arrived
/// ends it: a server that refuses a request before reading its body may close on unread bytes.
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
            Err(error) if error.kind() == ErrorKind::ConnectionReset && !answer.is_empty() => {
                return Ok(answer);
            }
            Err(error) => return Err(error),
        }
    }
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

/// What a control test may not do outside this module: each one waits without reading the
/// test's deadline.
const UNBOUNDED: [&str; 6] = [
    "Instant::now()",
    "set_read_timeout",
    "TcpStream::connect",
    "thread::sleep",
    "read_to_string(&mut",
    "read_to_end",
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
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spindle-control");
    for file in ["control.rs", "adversary_control.rs"] {
        let source = std::fs::read_to_string(tests.join(file)).expect("the test file is read");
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
