//! Adversary cases of wave 43 U2 (`story:qemu-pair-reply-acknowledged`): what the calling probe
//! does with its own end of stream once it has the reply. Loopback only, no VM.
//!
//! On loopback the server's kernel acknowledges at once, so the unit's cases pass for a `call`
//! that never shuts down its write side or never waits for the acknowledgement. These cases hold
//! the probe where the difference shows: its stdout is a pipe of one page that is full once the
//! reply line is in it, so the probe blocks on the line after the reply, socket still open; or
//! the test server advertises a small window and reads nothing, so the probe's line and its end
//! of stream stay unacknowledged until the server reads.
//!
//! `SPINDLE_QEMU_PROBE_UNDER_TEST` names another probe binary to run these cases against (a
//! mutant); unset, they run this crate's `spindle-qemu-probe`.

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// The line the probe sends in the cases that hold the reply line on the probe's stdout.
const MESSAGE: &str = "ping-from-host";

/// The probe's line once it has the reply to `MESSAGE`, with its newline: 27 bytes.
const REPLY_LINE: &str = "reply: pong ping-from-host\n";

/// The probe's line once its end of stream is acknowledged.
const ACKNOWLEDGED: &str = "end of stream acknowledged";

/// The size of the line the probe sends in the cases with a small window.
const LINE: usize = 6000;

/// How long the test server holds the probe's line unread.
const HOLD: Duration = Duration::from_secs(1);

/// How long the probe lingers for the acknowledgement of its end of stream where a case names
/// it with `--linger`, not the default 5 s (`story:test-step-headroom`).
const LINGER: Duration = Duration::from_secs(1);

fn probe_binary() -> String {
    std::env::var("SPINDLE_QEMU_PROBE_UNDER_TEST")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_spindle-qemu-probe").to_owned())
}

/// A probe, killed when the case ends.
struct Probe(Child);

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Probe {
    /// The probe's exit, if it comes within `within`.
    fn exit_within(&mut self, within: Duration) -> Option<ExitStatus> {
        let started = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().expect("polls the probe") {
                return Some(status);
            }
            if started.elapsed() >= within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn stderr(&mut self) -> String {
        let mut stderr = String::new();
        if let Some(mut pipe) = self.0.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        stderr
    }
}

/// A pipe whose buffer is one page; returns its read and write ends.
fn pipe_of_one_page() -> (File, OwnedFd) {
    let mut fds = [0; 2];
    // SAFETY: pipe2(2) writes two descriptors this case then owns; fcntl(2) on the write end.
    unsafe {
        assert_eq!(
            libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC),
            0,
            "pipe2: {}",
            std::io::Error::last_os_error()
        );
        let read = File::from_raw_fd(fds[0]);
        let write = OwnedFd::from_raw_fd(fds[1]);
        let page = 4096;
        assert!(
            libc::fcntl(write.as_raw_fd(), libc::F_SETPIPE_SZ, page) >= 0,
            "F_SETPIPE_SZ: {}",
            std::io::Error::last_os_error()
        );
        assert_eq!(
            libc::fcntl(write.as_raw_fd(), libc::F_GETPIPE_SZ),
            page,
            "precondition: a pipe of one page"
        );
        (read, write)
    }
}

/// A loopback listener whose connections advertise a window as small as the kernel allows.
fn listener_with_a_small_window() -> TcpListener {
    // SAFETY: socket(2), setsockopt(2), bind(2) and listen(2) on a descriptor this case owns;
    // the `TcpListener` takes it over and closes it.
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
        assert!(fd >= 0, "socket: {}", std::io::Error::last_os_error());
        let listener = TcpListener::from_raw_fd(fd);
        let size: libc::c_int = 1024;
        let set = libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_RCVBUF,
            std::ptr::addr_of!(size).cast(),
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        );
        assert_eq!(set, 0, "SO_RCVBUF: {}", std::io::Error::last_os_error());
        let address = libc::sockaddr_in {
            sin_family: libc::AF_INET as libc::sa_family_t,
            sin_port: 0,
            sin_addr: libc::in_addr {
                s_addr: u32::from_ne_bytes([127, 0, 0, 1]),
            },
            sin_zero: [0; 8],
        };
        let bound = libc::bind(
            fd,
            std::ptr::addr_of!(address).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        );
        assert_eq!(bound, 0, "bind: {}", std::io::Error::last_os_error());
        assert_eq!(
            libc::listen(fd, 1),
            0,
            "listen: {}",
            std::io::Error::last_os_error()
        );
        listener
    }
}

/// The bytes the server's kernel holds unread: what it has received and acknowledged.
fn received(stream: &TcpStream) -> usize {
    let mut queued: libc::c_int = 0;
    // SAFETY: ioctl(2) FIONREAD on a descriptor `stream` owns, writing one c_int.
    let done = unsafe { libc::ioctl(stream.as_raw_fd(), libc::FIONREAD, &mut queued) };
    assert_eq!(done, 0, "FIONREAD: {}", std::io::Error::last_os_error());
    usize::try_from(queued).unwrap_or_default()
}

/// A calling probe whose line the test server holds unread behind a small window, replied to
/// and with the server's end of stream sent; returns the probe, its stdout once it printed the
/// reply, and the server's side.
fn held_call(flags: &[&str]) -> (Probe, BufReader<ChildStdout>, TcpStream) {
    let listener = listener_with_a_small_window();
    let address = listener
        .local_addr()
        .expect("the listener's address")
        .to_string();
    let message = "x".repeat(LINE);
    let mut child = Command::new(probe_binary())
        .args(["call", &address, &message, "--within", "5"])
        .args(flags)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the probe starts");
    let mut stdout = BufReader::new(child.stdout.take().expect("the probe's stdout"));
    let probe = Probe(child);
    let (stream, _) = listener.accept().expect("the probe connects");
    writeln!(&stream, "pong held").expect("writes the reply");
    stream
        .shutdown(Shutdown::Write)
        .expect("ends the server's stream");
    let mut line = String::new();
    stdout
        .read_line(&mut line)
        .expect("the probe prints the reply");
    assert_eq!(line, "reply: pong held\n");
    (probe, stdout, stream)
}

/// A `call` that reads to the server's end of stream and waits for the acknowledgement of its
/// own, but never shuts down its write side, passes the unit's cases: on loopback its send
/// queue is empty at once and it prints `end of stream acknowledged`; its end of stream goes out
/// only when the process exits, which in a guest is when init powers off.
#[test]
fn a_calling_probe_sends_its_end_of_stream_before_it_reports_the_close() {
    let (mut stdout, write) = pipe_of_one_page();
    // Fill the page so the reply line fits with one byte to spare and the next line blocks.
    let filler = vec![b'#'; 4096 - REPLY_LINE.len() - 1];
    (&File::from(write.try_clone().expect("a second write end")))
        .write_all(&filler)
        .expect("fills the pipe");

    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let address = listener
        .local_addr()
        .expect("the listener's address")
        .to_string();
    let mut probe = Probe(
        Command::new(probe_binary())
            .args(["call", &address, MESSAGE, "--within", "5"])
            .stdout(Stdio::from(write))
            .stderr(Stdio::piped())
            .spawn()
            .expect("the probe starts"),
    );
    let (stream, _) = listener.accept().expect("the probe connects");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .expect("a read timeout");
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line).expect("reads the probe's line");
    assert_eq!(line.trim(), MESSAGE);
    writeln!(&stream, "pong {MESSAGE}").expect("writes the reply");
    stream
        .shutdown(Shutdown::Write)
        .expect("ends the server's stream");

    let mut rest = Vec::new();
    let ended = reader.read_to_end(&mut rest);
    let running = probe.0.try_wait().expect("polls the probe").is_none();
    match ended {
        Ok(_) => {}
        Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
            let _ = probe.0.kill();
            let _ = probe.0.wait();
            panic!(
                "the calling probe had read the reply and the server's end of stream, and was \
                 still running 3 s later (running: {running}), and had not sent its own end of \
                 stream: it does not shut down its write side, and its close goes out only when \
                 the process exits; stderr:\n{}",
                probe.stderr()
            );
        }
        Err(error) => panic!("reading the probe's end of stream: {error}"),
    }
    assert!(
        running,
        "precondition: the probe was meant to be held on its stdout once it printed the reply"
    );
    assert!(rest.is_empty(), "the probe sent {} more bytes", rest.len());

    let mut printed = String::new();
    stdout
        .read_to_string(&mut printed)
        .expect("reads the probe's stdout");
    let status = probe
        .exit_within(Duration::from_secs(5))
        .expect("the probe exits once its stdout is read");
    let printed = printed.trim_start_matches('#');
    assert!(
        status.success(),
        "the probe exited {status}; stdout:\n{printed}stderr:\n{}",
        probe.stderr()
    );
    assert_eq!(printed, format!("{REPLY_LINE}{ACKNOWLEDGED}\n"));
}

/// A `call` that shuts down its write side but does not wait for the acknowledgement (or waits
/// with a linger of 0) passes the unit's cases: on loopback the acknowledgement is there at once.
#[test]
fn a_calling_probe_runs_until_its_end_of_stream_is_acknowledged() {
    let (mut probe, mut stdout, stream) = held_call(&[]);

    let early = probe.exit_within(HOLD);
    let held = received(&stream);
    assert!(
        held < LINE,
        "precondition: the server was meant to hold less than the probe's {LINE}-byte line, \
         holds {held}"
    );
    if let Some(status) = early {
        let mut rest = String::new();
        let _ = stdout.read_to_string(&mut rest);
        panic!(
            "the calling probe exited {status} within {HOLD:?} of its shutdown, printing {:?}, \
             while the server had acknowledged {held} of the {} bytes of its line and not its \
             end of stream: in a guest init powers off now, before the server has the close; \
             stderr:\n{}",
            rest.trim(),
            LINE + 1,
            probe.stderr()
        );
    }

    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read timeout");
    let mut line = Vec::new();
    (&stream)
        .read_to_end(&mut line)
        .expect("reads the probe's line to its end of stream");
    assert_eq!(line.len(), LINE + 1, "the probe's whole line arrives");
    let status = probe
        .exit_within(Duration::from_secs(5))
        .expect("the probe exits once its end of stream is acknowledged");
    let mut rest = String::new();
    let _ = stdout.read_to_string(&mut rest);
    assert!(
        status.success(),
        "the probe exited {status}; stdout:\n{rest}stderr:\n{}",
        probe.stderr()
    );
    assert_eq!(rest, format!("{ACKNOWLEDGED}\n"));
}

/// D2: once it has the reply, `call` ends OK in every case and names why its close was not
/// acknowledged. The unit tests this only on `close_acknowledged` with a scripted reader. About
/// 1 s: the probe's linger, named with `--linger`.
#[test]
fn a_calling_probe_ends_ok_naming_an_end_of_stream_never_acknowledged() {
    let (mut probe, mut stdout, stream) = held_call(&["--linger", "1"]);
    let shut = Instant::now();

    let status = probe.exit_within(LINGER + Duration::from_secs(3));
    let after = shut.elapsed();
    let held = received(&stream);
    assert!(
        held < LINE,
        "precondition: the server was meant to hold less than the probe's {LINE}-byte line, \
         holds {held}"
    );
    let mut rest = String::new();
    if status.is_some() {
        let _ = stdout.read_to_string(&mut rest);
    }
    let stderr = probe.stderr();
    let status = status.unwrap_or_else(|| {
        panic!(
            "the calling probe still ran {after:?} after the server's end of stream, past its \
             linger of {LINGER:?}"
        )
    });
    assert!(
        status.success(),
        "the calling probe had the reply and exited {status}; stdout:\n{rest}stderr:\n{stderr}"
    );
    assert!(
        after >= LINGER - Duration::from_millis(500),
        "the calling probe exited {after:?} after the server's end of stream, before its linger \
         of {LINGER:?} had passed; stdout:\n{rest}"
    );
    let lines = rest.lines().collect::<Vec<_>>();
    let prefix = "end of stream not acknowledged: the acknowledgement did not arrive within 1s, ";
    assert!(
        matches!(
            lines.as_slice(),
            [reason] if reason.strip_prefix(prefix).and_then(|bytes| bytes
                .strip_suffix(" bytes unacknowledged"))
                .and_then(|bytes| bytes.parse::<usize>().ok())
                .is_some_and(|bytes| bytes > 0)
        ),
        "after the reply the calling probe printed {lines:?}, not one line naming the \
         acknowledgement that did not arrive within {LINGER:?} and the bytes left; \
         stderr:\n{stderr}"
    );
}

/// A server that sends more after its reply: the probe reads it to the end of stream and its
/// close is acknowledged.
#[test]
fn a_calling_probe_reads_past_more_data_after_the_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback listener");
    let address = listener
        .local_addr()
        .expect("the listener's address")
        .to_string();
    let mut probe = Probe(
        Command::new(probe_binary())
            .args(["call", &address, MESSAGE, "--within", "5"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the probe starts"),
    );
    let mut stdout = BufReader::new(probe.0.stdout.take().expect("the probe's stdout"));
    let (stream, _) = listener.accept().expect("the probe connects");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read timeout");
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line).expect("reads the probe's line");
    let mut more = format!("pong {MESSAGE}\n").into_bytes();
    more.extend(std::iter::repeat_n(b'z', 100_000));
    (&stream)
        .write_all(&more)
        .expect("writes the reply and more");
    stream
        .shutdown(Shutdown::Write)
        .expect("ends the server's stream");
    let mut rest = Vec::new();
    reader
        .read_to_end(&mut rest)
        .expect("reads to the probe's end of stream");
    let status = probe
        .exit_within(Duration::from_secs(5))
        .expect("the probe exits");
    let mut printed = String::new();
    let _ = stdout.read_to_string(&mut printed);
    assert!(
        status.success(),
        "the probe exited {status}; stdout:\n{printed}stderr:\n{}",
        probe.stderr()
    );
    assert_eq!(printed, format!("{REPLY_LINE}{ACKNOWLEDGED}\n"));
}
