//! The guest probe run on the host, over loopback only: no VM boots here
//! (`story:qemu-tcp-test-intermittent`).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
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
