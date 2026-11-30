//! `spindle-qemu-probe`: a guest-side probe of a microVM's network and resources.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};

/// How long one side of an exchange waits for the other before it fails.
const EXCHANGE: Duration = Duration::from_secs(30);

#[derive(Debug, Parser)]
#[command(name = "spindle-qemu-probe", about = "Probe a spindle microVM guest")]
struct Cli {
    #[command(subcommand)]
    command: Probe,
}

#[derive(Debug, Subcommand)]
enum Probe {
    /// Accept one TCP connection, answer its line with `pong <line>`, print `served <peer>`.
    Serve {
        /// The address to listen on.
        listen: SocketAddr,
        /// How many seconds to wait for the caller to acknowledge the reply.
        #[arg(long, value_name = "SECONDS", default_value_t = 5)]
        linger: u64,
    },
    /// Connect (retrying), send a line, print `reply: <answer>`.
    Call {
        /// The address to connect to.
        address: SocketAddr,
        /// The line to send.
        message: String,
        /// Give up connecting after this many seconds.
        #[arg(long, default_value_t = 60)]
        within: u64,
        /// How many seconds to wait for the server to acknowledge this side's end of stream.
        #[arg(long, value_name = "SECONDS", default_value_t = 5)]
        linger: u64,
    },
    /// Print `cpus=<n>`, `mem_total_kib=<n>` and the launch plan's `instance=<id>`.
    Facts,
    /// Count one command, start the telemetry sender `SPINDLE_TELEMETRY` names, and exit once it
    /// has sent this many frames.
    Telemetry {
        /// The frames to send.
        #[arg(long, default_value_t = 3)]
        frames: u64,
        /// Give up after this many seconds.
        #[arg(long, default_value_t = 60)]
        within: u64,
    },
    /// Exit with this status.
    Exit {
        /// The exit status.
        code: u8,
    },
    /// Print `guest log: caf\xe9`, a line holding a byte that is not UTF-8, and exit 0.
    Rawbyte,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Probe::Serve { listen, linger } => report(serve(listen, Duration::from_secs(linger))),
        Probe::Call {
            address,
            message,
            within,
            linger,
        } => report(call(
            address,
            &message,
            Duration::from_secs(within),
            Duration::from_secs(linger),
        )),
        Probe::Facts => report(facts()),
        Probe::Telemetry { frames, within } => {
            report(telemetry(frames, Duration::from_secs(within)))
        }
        Probe::Exit { code } => ExitCode::from(code),
        Probe::Rawbyte => report(rawbyte()),
    }
}

fn rawbyte() -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    out.write_all(b"guest log: caf\xe9\n")
        .and_then(|()| out.flush())
        .map_err(|error| format!("stdout: {error}"))
}

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("spindle-qemu-probe: {error}");
            ExitCode::FAILURE
        }
    }
}

fn serve(listen: SocketAddr, linger: Duration) -> Result<(), String> {
    let listener = TcpListener::bind(listen).map_err(|error| format!("bind {listen}: {error}"))?;
    println!("listening {listen}");
    let (stream, peer) = listener
        .accept()
        .map_err(|error| format!("accept: {error}"))?;
    stream
        .set_read_timeout(Some(EXCHANGE))
        .map_err(|error| format!("read timeout: {error}"))?;
    let mut line = String::new();
    BufReader::new(&stream)
        .read_line(&mut line)
        .map_err(|error| format!("read: {error}"))?;
    writeln!(&stream, "pong {}", line.trim()).map_err(|error| format!("write: {error}"))?;
    stream
        .shutdown(Shutdown::Write)
        .map_err(|error| format!("shutdown: {error}"))?;
    // The guest powers off once this probe exits, so the reply must reach the caller first: wait
    // until the caller has acknowledged every byte of it, at most `linger`, and fail naming the
    // caller if it has not. Do not wait for the caller to close its own side: the caller's guest
    // powers off once it has the reply, and nothing sends that close again if it is lost.
    // A linger past what the clock can hold waits as long as it takes.
    let deadline = Instant::now().checked_add(linger);
    loop {
        let unacknowledged = unacknowledged(&stream)?;
        if unacknowledged == 0 {
            break;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(format!(
                "{unacknowledged} bytes of the reply to {peer} not acknowledged within {linger:?}"
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(stream);
    println!("served {peer}");
    Ok(())
}

/// The bytes written to `stream` that its peer has not acknowledged yet (`SIOCOUTQ`).
#[cfg(target_os = "linux")]
fn unacknowledged(stream: &TcpStream) -> Result<usize, String> {
    use std::os::fd::AsRawFd;

    let mut queued: libc::c_int = 0;
    // SAFETY: ioctl(2) SIOCOUTQ (`TIOCOUTQ` on a socket) on a descriptor `stream` owns, writing
    // one c_int.
    let done = unsafe { libc::ioctl(stream.as_raw_fd(), libc::TIOCOUTQ, &mut queued) };
    if done != 0 {
        return Err(format!("SIOCOUTQ: {}", std::io::Error::last_os_error()));
    }
    Ok(usize::try_from(queued).unwrap_or_default())
}

/// The probe runs in Linux guests only; elsewhere it cannot tell what the peer acknowledged.
#[cfg(not(target_os = "linux"))]
fn unacknowledged(_stream: &TcpStream) -> Result<usize, String> {
    Err("the unacknowledged bytes of a connection are read on Linux only".to_owned())
}

fn call(
    address: SocketAddr,
    message: &str,
    within: Duration,
    linger: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + within;
    let stream = loop {
        match TcpStream::connect_timeout(&address, Duration::from_secs(1)) {
            Ok(stream) => break stream,
            Err(error) if Instant::now() < deadline => {
                let _ = error;
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(error) => return Err(format!("connect {address}: {error}")),
        }
    };
    stream
        .set_read_timeout(Some(EXCHANGE))
        .map_err(|error| format!("read timeout: {error}"))?;
    writeln!(&stream, "{message}").map_err(|error| format!("write: {error}"))?;
    let mut reader = BufReader::new(&stream);
    let mut reply = String::new();
    reader
        .read_line(&mut reply)
        .map_err(|error| format!("read: {error}"))?;
    println!("reply: {}", reply.trim());
    // The guest powers off once this probe exits. The server's kernel may not have the
    // acknowledgement of its reply yet, and the serving probe fails if it does not get it. So read
    // to the server's end of stream, send this side's, and wait until the server acknowledges
    // it: that segment carries the acknowledgement of the reply. The reply is in hand, so how
    // the close ended is printed and the call ends OK either way.
    match end_exchange(&stream, reader, linger) {
        Ok(()) => println!("end of stream acknowledged"),
        Err(reason) => println!("end of stream not acknowledged: {reason}"),
    }
    Ok(())
}

/// Reads `reader` to the server's end of stream, shuts down this side's write side and waits,
/// at most `linger`, until the server has acknowledged this side's end of stream.
fn end_exchange(
    stream: &TcpStream,
    mut reader: BufReader<&TcpStream>,
    linger: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + EXCHANGE;
    let late = || format!("the server's end of stream did not arrive within {EXCHANGE:?}");
    let mut buffer = [0; 512];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(late());
            }
            Err(error) => {
                return Err(format!(
                    "the server's end of stream did not arrive: {error}"
                ));
            }
        }
        if Instant::now() >= deadline {
            return Err(late());
        }
    }
    stream
        .shutdown(Shutdown::Write)
        .map_err(|error| format!("shutdown: {error}"))?;
    match close_acknowledged(|| unacknowledged(stream), linger)? {
        Wait::Acknowledged => Ok(()),
        Wait::Unacknowledged(bytes) => Err(format!(
            "the acknowledgement did not arrive within {linger:?}, {bytes} bytes unacknowledged"
        )),
    }
}

/// How a wait for the peer to acknowledge what this side sent ended.
#[derive(Debug, PartialEq, Eq)]
enum Wait {
    /// The send queue reached 0.
    Acknowledged,
    /// The bytes still unacknowledged once the linger had passed.
    Unacknowledged(usize),
}

/// Polls `queued`, a reader of the bytes the peer has not acknowledged yet, until it returns 0
/// or `linger` has passed; a failed read ends the wait with its error. A linger past what the
/// clock can hold waits as long as it takes.
fn close_acknowledged(
    mut queued: impl FnMut() -> Result<usize, String>,
    linger: Duration,
) -> Result<Wait, String> {
    let deadline = Instant::now().checked_add(linger);
    loop {
        let unacknowledged = queued()?;
        if unacknowledged == 0 {
            return Ok(Wait::Acknowledged);
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Ok(Wait::Unacknowledged(unacknowledged));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn facts() -> Result<(), String> {
    let cpus = std::thread::available_parallelism()
        .map_err(|error| format!("cpus: {error}"))?
        .get();
    println!("cpus={cpus}");
    let meminfo = std::fs::read_to_string("/proc/meminfo")
        .map_err(|error| format!("/proc/meminfo: {error}"))?;
    let total = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .and_then(|rest| {
            rest.trim()
                .trim_end_matches("kB")
                .trim()
                .parse::<u64>()
                .ok()
        })
        .ok_or("/proc/meminfo has no MemTotal")?;
    println!("mem_total_kib={total}");
    let plan = std::fs::read_to_string("/etc/spindle/launch.json")
        .map_err(|error| format!("/etc/spindle/launch.json: {error}"))?;
    let plan: serde_json::Value =
        serde_json::from_str(&plan).map_err(|error| format!("launch.json: {error}"))?;
    println!(
        "instance={}",
        plan["instance_id"].as_str().unwrap_or_default()
    );
    Ok(())
}

fn telemetry(frames: u64, within: Duration) -> Result<(), String> {
    use spindle_telemetry::{Catalogue, Counter, Counters, Key, Kind, Outcome, Record, Source};

    let command = "probe.Ping";
    let counters = std::sync::Arc::new(Counters::new(Catalogue {
        component: "probe".to_owned(),
        counters: vec![Counter {
            name: format!("command.{command}.ok"),
            kind: Kind::Counter,
            source: Source::Kernel,
            key: Key::Outcome {
                command: command.to_owned(),
                outcome: "ok".to_owned(),
            },
        }],
    }));
    spindle_telemetry::Telemetry::record(
        counters.as_ref(),
        Record::Command {
            command,
            outcome: Outcome::Declared("ok"),
            elapsed: Duration::from_micros(5),
        },
    );
    let sender =
        spindle_telemetry::Sender::from_env(counters)?.ok_or("no SPINDLE_TELEMETRY is set")?;
    let sent = sender.wait_until_sent(frames, within);
    println!(
        "telemetry sent={} dropped={}",
        sender.sent(),
        sender.dropped()
    );
    if !sent {
        return Err(format!("{frames} frames were not sent within {within:?}"));
    }
    // The guest powers off when this probe exits; give the last frame time to leave it.
    std::thread::sleep(Duration::from_secs(1));
    sender.stop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Wait, close_acknowledged};

    #[test]
    fn close_acknowledged_waits_until_the_queue_is_empty() {
        let mut queue = [21, 21, 0].into_iter();
        let mut polls = 0;
        let wait = close_acknowledged(
            || {
                polls += 1;
                Ok(queue.next().unwrap_or_default())
            },
            Duration::from_secs(5),
        );
        assert_eq!(wait, Ok(Wait::Acknowledged));
        assert_eq!(polls, 3, "the send queue was read {polls} times, not 3");
    }

    #[test]
    fn close_acknowledged_gives_up_after_linger() {
        let linger = Duration::from_millis(200);
        let started = Instant::now();
        let wait = close_acknowledged(|| Ok(21), linger);
        let waited = started.elapsed();
        assert_eq!(wait, Ok(Wait::Unacknowledged(21)));
        assert!(
            waited >= linger && waited <= Duration::from_secs(1),
            "the wait ended after {waited:?}, linger {linger:?}"
        );
    }

    #[test]
    fn close_acknowledged_reports_a_failed_read() {
        let mut polls = 0;
        let started = Instant::now();
        let wait = close_acknowledged(
            || {
                polls += 1;
                Err("SIOCOUTQ: Bad file descriptor".to_owned())
            },
            Duration::from_secs(5),
        );
        let waited = started.elapsed();
        assert_eq!(wait, Err("SIOCOUTQ: Bad file descriptor".to_owned()));
        assert_eq!(
            polls, 1,
            "the send queue was read {polls} times after it failed"
        );
        assert!(
            waited < Duration::from_millis(100),
            "the wait ended {waited:?} after a failed read"
        );
    }
}
