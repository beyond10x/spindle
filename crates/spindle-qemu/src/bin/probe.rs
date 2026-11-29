//! `spindle-qemu-probe`: a guest-side probe of a microVM's network and resources.

use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};

/// How long one side of an exchange waits for the other before it fails.
const EXCHANGE: Duration = Duration::from_secs(30);

/// How long the serving side waits for the caller to acknowledge its reply.
const LINGER: Duration = Duration::from_secs(5);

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
        Probe::Serve { listen } => report(serve(listen)),
        Probe::Call {
            address,
            message,
            within,
        } => report(call(address, &message, Duration::from_secs(within))),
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

fn serve(listen: SocketAddr) -> Result<(), String> {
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
    // until the caller has acknowledged every byte of it, at most `LINGER`, and fail naming the
    // caller if it has not. Do not wait for the caller to close its own side: the caller's guest
    // powers off once it has the reply, and nothing sends that close again if it is lost.
    let deadline = Instant::now() + LINGER;
    loop {
        let unacknowledged = unacknowledged(&stream)?;
        if unacknowledged == 0 {
            break;
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{unacknowledged} bytes of the reply to {peer} not acknowledged within {LINGER:?}"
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

fn call(address: SocketAddr, message: &str, within: Duration) -> Result<(), String> {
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
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|error| format!("read: {error}"))?;
    println!("reply: {}", reply.trim());
    Ok(())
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
