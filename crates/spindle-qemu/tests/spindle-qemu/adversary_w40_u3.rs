//! Adversary cases of wave 40 U3 (`story:qemu-tcp-test-intermittent`): what the serving probe
//! does with a reply its caller has not acknowledged yet. Loopback only, no VM.
//!
//! The caller here holds a small receive buffer and reads nothing for a while, so part of the
//! probe's reply stays unsent and unacknowledged: on loopback that is the one way to hold a
//! reply unacknowledged without a VM, standing in for a lost segment or a stalled calling guest.
//!
//! `SPINDLE_QEMU_PROBE_UNDER_TEST` names another probe binary to run these cases against (a
//! mutant); unset, they run this crate's `spindle-qemu-probe`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::fd::{AsRawFd, FromRawFd};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// The line the caller sends; the reply is `pong <line>\n`, larger than the caller's window.
const LINE: usize = 6000;

fn probe_binary() -> String {
    std::env::var("SPINDLE_QEMU_PROBE_UNDER_TEST")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_spindle-qemu-probe").to_owned())
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("a free loopback port")
}

/// A serving probe, killed when the case ends.
struct Serving {
    child: Child,
    stdout: BufReader<ChildStdout>,
    port: u16,
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Serving {
    /// A serving probe started with `flags` after its address.
    fn start(flags: &[&str]) -> Self {
        let port = free_port();
        let address = format!("127.0.0.1:{port}");
        let mut child = Command::new(probe_binary())
            .args(["serve", &address])
            .args(flags)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the probe starts");
        let mut stdout = BufReader::new(child.stdout.take().expect("the probe's stdout"));
        let mut listening = String::new();
        stdout
            .read_line(&mut listening)
            .expect("the probe says it listens");
        assert_eq!(listening.trim(), format!("listening {address}"));
        Self {
            child,
            stdout,
            port,
        }
    }

    /// The probe's exit, if it comes within `within`.
    fn exit_within(&mut self, within: Duration) -> Option<ExitStatus> {
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("polls the probe") {
                return Some(status);
            }
            if started.elapsed() >= within {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// What the probe printed after `listening`; call only once it has exited.
    fn rest(&mut self) -> String {
        let mut rest = String::new();
        let _ = self.stdout.read_to_string(&mut rest);
        rest
    }
}

/// A caller whose receive buffer is as small as the kernel allows, set before it connects
/// so the window it advertises is small from the start.
fn caller_with_a_small_window(port: u16) -> TcpStream {
    // SAFETY: socket(2), setsockopt(2) and connect(2) on a descriptor this case owns; the
    // `TcpStream` takes it over and closes it.
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
        assert!(fd >= 0, "socket: {}", std::io::Error::last_os_error());
        let stream = TcpStream::from_raw_fd(fd);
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
            sin_port: port.to_be(),
            sin_addr: libc::in_addr {
                s_addr: u32::from_ne_bytes([127, 0, 0, 1]),
            },
            sin_zero: [0; 8],
        };
        let connected = libc::connect(
            fd,
            std::ptr::addr_of!(address).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        );
        assert_eq!(connected, 0, "connect: {}", std::io::Error::last_os_error());
        stream
    }
}

/// The bytes the caller's kernel holds unread: what it has received and acknowledged.
fn received(stream: &TcpStream) -> usize {
    let mut queued: libc::c_int = 0;
    // SAFETY: ioctl(2) FIONREAD on a descriptor `stream` owns, writing one c_int.
    let done = unsafe { libc::ioctl(stream.as_raw_fd(), libc::FIONREAD, &mut queued) };
    assert_eq!(done, 0, "FIONREAD: {}", std::io::Error::last_os_error());
    usize::try_from(queued).unwrap_or_default()
}

fn send_line(stream: &TcpStream) -> usize {
    let mut line = "x".repeat(LINE);
    line.push('\n');
    (&*stream).write_all(line.as_bytes()).expect("sends a line");
    "pong ".len() + LINE + 1
}

#[test]
fn a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged() {
    // A linger of 1 s, not the default 5 s, keeps the case short (`story:test-step-headroom`).
    let mut probe = Serving::start(&["--linger", "1"]);
    let caller = caller_with_a_small_window(probe.port);
    let reply = send_line(&caller);

    // The caller reads nothing for longer than the probe lingers; the probe ends within 3 s, so a
    // `serve` that ignores `--linger` fails here.
    let status = probe.exit_within(Duration::from_secs(3));
    let held = received(&caller);
    assert!(
        held < reply,
        "precondition: the caller was meant to hold less than the {reply}-byte reply, holds {held}"
    );
    let status =
        status.expect("a probe given --linger 1 ends within 3 s of an unacknowledged reply");
    let stdout = probe.rest();
    assert!(
        !status.success(),
        "the serving probe exited {status} and printed {:?} while its caller had received \
         and acknowledged {held} of the {reply} bytes of its reply: in a guest init powers \
         off now, the rest of the reply is lost, and the probe reported it served",
        stdout.trim()
    );
}

#[test]
fn a_serving_probe_runs_until_its_reply_is_acknowledged() {
    let mut probe = Serving::start(&[]);
    let caller = caller_with_a_small_window(probe.port);
    let reply = send_line(&caller);

    // Hold the reply unacknowledged for 2 s, well inside the probe's linger.
    let early = probe.exit_within(Duration::from_secs(2));
    let held = received(&caller);
    assert!(
        held < reply,
        "precondition: the caller was meant to hold less than the {reply}-byte reply, holds {held}"
    );
    if let Some(status) = early {
        let stdout = probe.rest();
        panic!(
            "the serving probe exited {status} and printed {:?} while its caller had received \
             and acknowledged {held} of the {reply} bytes of its reply: in a guest init powers \
             off now and the rest of the reply is lost",
            stdout.trim()
        );
    }

    caller
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read timeout");
    let mut line = String::new();
    BufReader::new(&caller)
        .read_line(&mut line)
        .expect("reads the whole reply once it reads");
    assert_eq!(line.len(), reply, "the whole reply arrives");
    assert!(line.starts_with("pong xxx"), "the reply: {:?}", &line[..16]);
    let status = probe
        .exit_within(Duration::from_secs(5))
        .expect("the probe exits once its reply is acknowledged");
    assert!(status.success(), "the serving probe exited {status}");
}

/// Adversary of wave 54 U1 (`story:test-step-headroom`): the case above names `--linger 1` and
/// passes when the probe has not exited by 3 s, so it passes whether `serve` reads `--linger` or
/// keeps 5 s. Here the probe must end within 3 s, failing, as a linger of 1 s makes it.
#[test]
fn adversary_w54_u1_a_serving_probe_given_a_linger_of_one_second_fails_at_one_second() {
    let mut probe = Serving::start(&["--linger", "1"]);
    let caller = caller_with_a_small_window(probe.port);
    let reply = send_line(&caller);

    let status = probe.exit_within(Duration::from_secs(3));
    let held = received(&caller);
    assert!(
        held < reply,
        "precondition: the caller was meant to hold less than the {reply}-byte reply, holds {held}"
    );
    let status =
        status.expect("a probe given --linger 1 ends within 3 s of an unacknowledged reply");
    assert!(!status.success(), "the serving probe exited {status}");
}

/// Adversary of wave 54 U1: `--linger` takes any `u64`. A value too large to add to the clock
/// panics in `serve` (`Instant::now() + linger`) once the reply is written, where it could be
/// refused when the arguments are read, or waited as far as the clock goes.
#[test]
fn adversary_w54_u1_a_huge_linger_does_not_panic() {
    let mut probe = Serving::start(&["--linger", &u64::MAX.to_string()]);
    let caller = TcpStream::connect(("127.0.0.1", probe.port)).expect("connects");
    let _ = send_line(&caller);
    caller
        .set_read_timeout(Some(Duration::from_secs(3)))
        .expect("a read timeout");
    let mut line = String::new();
    let _ = BufReader::new(&caller).read_line(&mut line);
    drop(caller);
    if let Some(status) = probe.exit_within(Duration::from_secs(3)) {
        assert_ne!(
            status.code(),
            Some(101),
            "the serving probe given --linger {} panicked (exit 101)",
            u64::MAX
        );
    }
}
