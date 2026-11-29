//! The guest probe run on the host, over loopback only: no VM boots here
//! (`story:qemu-tcp-test-intermittent`, `story:qemu-pair-reply-acknowledged`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const PROBE: &str = env!("CARGO_BIN_EXE_spindle-qemu-probe");

/// How long a serving probe may run once its reply has been read.
const EXIT_WITHIN: Duration = Duration::from_secs(5);

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("a free loopback port")
}

/// Kills the probe when the test ends early.
struct Probe(Child);

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The guest helper of `adversary::a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report`
/// (`story:qemu-console-helper-built-once`): one line holding a byte that is not UTF-8.
#[test]
fn the_rawbyte_probe_writes_a_line_holding_a_byte_that_is_not_utf8() {
    let output = Command::new(PROBE)
        .arg("rawbyte")
        .output()
        .expect("the probe runs");
    assert!(
        output.status.success(),
        "spindle-qemu-probe rawbyte exited {}; stderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        b"guest log: caf\xe9\n",
        "spindle-qemu-probe rawbyte wrote {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn a_serving_probe_exits_once_its_reply_is_sent() {
    let address = format!("127.0.0.1:{}", free_port());
    let mut probe = Probe(
        Command::new(PROBE)
            .args(["serve", &address])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the probe starts"),
    );
    let mut stdout = BufReader::new(probe.0.stdout.take().expect("the probe's stdout"));
    let mut listening = String::new();
    stdout
        .read_line(&mut listening)
        .expect("the probe says it listens");
    assert_eq!(listening.trim(), format!("listening {address}"));

    let stream = TcpStream::connect(&address).expect("connects to the probe");
    stream
        .set_read_timeout(Some(EXIT_WITHIN))
        .expect("a read timeout");
    writeln!(&stream, "ping-from-host").expect("sends a line");
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .expect("reads the reply");
    assert_eq!(reply.trim(), "pong ping-from-host");

    // The connection stays open: the probe must not wait for this side to close it.
    let replied = Instant::now();
    let status = loop {
        if let Some(status) = probe.0.try_wait().expect("polls the probe") {
            break status;
        }
        if replied.elapsed() >= EXIT_WITHIN {
            panic!(
                "the serving probe still ran {EXIT_WITHIN:?} after its reply was read, \
                 with the caller's connection open"
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let exited = replied.elapsed();
    drop(stream);
    let mut rest = String::new();
    let _ = std::io::Read::read_to_string(&mut stdout, &mut rest);
    let mut stderr = String::new();
    if let Some(mut pipe) = probe.0.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut pipe, &mut stderr);
    }
    assert!(
        status.success(),
        "the serving probe exited {status} after {exited:?}; stdout:\n{rest}\nstderr:\n{stderr}"
    );
    assert!(
        rest.lines()
            .any(|line| line.starts_with("served 127.0.0.1:")),
        "the serving probe did not say whom it served; stdout:\n{rest}"
    );
}

/// The line a calling probe sends in these cases.
const MESSAGE: &str = "ping-from-host";

/// The line a calling probe prints once it has the reply to `MESSAGE`.
const REPLY: &str = "reply: pong ping-from-host";

/// How long the test server holds its write side open after its reply.
const HOLD: Duration = Duration::from_secs(1);

/// A calling probe connected to a test server of the case, killed when the case ends.
struct Calling {
    probe: Probe,
    stdout: BufReader<ChildStdout>,
}

impl Calling {
    /// Starts `call` against a listener of the case, accepts its connection, reads its line and
    /// writes the reply; returns the server's side of the connection.
    fn replied() -> (Self, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
        let address = listener
            .local_addr()
            .expect("the listener's address")
            .to_string();
        let mut child = Command::new(PROBE)
            .args(["call", &address, MESSAGE, "--within", "5"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the probe starts");
        let stdout = BufReader::new(child.stdout.take().expect("the probe's stdout"));
        let call = Self {
            probe: Probe(child),
            stdout,
        };
        let (stream, _) = listener.accept().expect("the probe connects");
        stream
            .set_read_timeout(Some(EXIT_WITHIN))
            .expect("a read timeout");
        let mut line = String::new();
        BufReader::new(&stream)
            .read_line(&mut line)
            .expect("reads the probe's line");
        assert_eq!(line.trim(), MESSAGE);
        writeln!(&stream, "pong {MESSAGE}").expect("writes the reply");
        (call, stream)
    }

    /// The probe's exit, if it comes within `within`.
    fn exit_within(&mut self, within: Duration) -> Option<ExitStatus> {
        let started = Instant::now();
        loop {
            if let Some(status) = self.probe.0.try_wait().expect("polls the probe") {
                return Some(status);
            }
            if started.elapsed() >= within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// What the probe printed on stdout that the case has not read, and on stderr; call only
    /// once it has exited.
    fn output(&mut self) -> (String, String) {
        let mut stdout = String::new();
        let _ = self.stdout.read_to_string(&mut stdout);
        let mut stderr = String::new();
        if let Some(mut pipe) = self.probe.0.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        (stdout, stderr)
    }
}

/// Closes `stream` with a reset: `SO_LINGER` 0, then close.
fn reset(stream: TcpStream) {
    let linger = libc::linger {
        l_onoff: 1,
        l_linger: 0,
    };
    // SAFETY: setsockopt(2) SO_LINGER on a descriptor `stream` owns, reading one `linger`.
    let set = unsafe {
        libc::setsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_LINGER,
            std::ptr::addr_of!(linger).cast(),
            std::mem::size_of::<libc::linger>() as libc::socklen_t,
        )
    };
    assert_eq!(set, 0, "SO_LINGER: {}", std::io::Error::last_os_error());
    drop(stream);
}

/// In a guest, init powers off once the calling probe exits; an exit on the reply line alone
/// can come before the server's kernel has the acknowledgement of its reply
/// (`story:qemu-pair-reply-acknowledged`).
#[test]
fn a_calling_probe_waits_for_the_servers_end_of_stream() {
    let (mut call, stream) = Calling::replied();
    let written = Instant::now();
    if let Some(status) = call.exit_within(HOLD) {
        let exited = written.elapsed();
        let (stdout, stderr) = call.output();
        panic!(
            "the calling probe exited {status} {exited:?} after the reply was written, while \
             the server held its write side open for {HOLD:?}: in a guest init powers off now, \
             before the server has the acknowledgement of its reply; stdout:\n{stdout}\
             stderr:\n{stderr}"
        );
    }
    stream
        .shutdown(Shutdown::Write)
        .expect("ends the server's stream");
    let status = call.exit_within(EXIT_WITHIN);
    let exited = written.elapsed();
    let (stdout, stderr) = call.output();
    assert!(
        status.is_some_and(|status| status.success()),
        "the calling probe exited {status:?} {exited:?} after the reply was written; \
         stdout:\n{stdout}stderr:\n{stderr}"
    );
    assert!(
        exited >= HOLD,
        "the calling probe exited {exited:?} after the reply, before the server's end of stream"
    );
    assert_eq!(
        stdout.lines().next(),
        Some(REPLY),
        "the calling probe did not print the reply first; stdout:\n{stdout}"
    );
}

#[test]
fn a_calling_probe_reports_its_close_acknowledged() {
    let (mut call, stream) = Calling::replied();
    stream
        .shutdown(Shutdown::Write)
        .expect("ends the server's stream");
    let status = call.exit_within(EXIT_WITHIN);
    let (stdout, stderr) = call.output();
    assert!(
        status.is_some_and(|status| status.success()),
        "the calling probe exited {status:?}; stdout:\n{stdout}stderr:\n{stderr}"
    );
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [REPLY, "end of stream acknowledged"],
        "stderr:\n{stderr}"
    );
    drop(stream);
}

#[test]
fn a_calling_probe_ends_ok_when_the_server_resets_after_its_reply() {
    let (mut call, stream) = Calling::replied();
    // Reset only once the probe has printed the reply, so the reset cannot discard it unread.
    let mut line = String::new();
    call.stdout
        .read_line(&mut line)
        .expect("the probe prints the reply");
    assert_eq!(line.trim_end(), REPLY);
    reset(stream);
    let status = call.exit_within(EXIT_WITHIN);
    let (stdout, stderr) = call.output();
    assert!(
        status.is_some_and(|status| status.success()),
        "the calling probe exited {status:?} after a reset that followed its reply; \
         stdout:\n{line}{stdout}stderr:\n{stderr}"
    );
    let lines = stdout.lines().collect::<Vec<_>>();
    assert!(
        matches!(
            lines.as_slice(),
            [reason] if reason.starts_with("end of stream not acknowledged: ")
                && reason.contains("reset")
        ),
        "after the reply the calling probe printed {lines:?}, not one line naming the reset as \
         why its close was not acknowledged; stderr:\n{stderr}"
    );
}
