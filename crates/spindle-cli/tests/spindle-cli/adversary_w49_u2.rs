//! Adversary, wave 49 unit 2 (`story:run-reads-cloudspec-environment`): the secret header and the
//! caller header of a run whose trusted caller comes from the `CLOUDSPEC_ESS_*` environment.
//!
//! Each case starts `b10x-spindle run` with every `CLOUDSPEC_ESS_*` variable of the test's
//! environment removed from its child and only the case's own set, on loopback.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

const PORCH: &str = "crates/spindle-cli/tests/fixtures/trusted-caller";
const LAPTOP: &str = "examples/environments/laptop.toml";
const CALLER_HEADER: &str = "X-Spindle-Caller";
const DEFAULT_SECRET_HEADER: &str = "Spindle-Proxy-Secret";
const NAMED: &str = "X-Proxy-Token";
const TOKEN: &str = "Rk5wNb8tYc2hJs7d";

const CALLER: &str = "CLOUDSPEC_ESS_CALLER_HEADER";
const SECRET_HEADER: &str = "CLOUDSPEC_ESS_SECRET_HEADER";
const TRUSTED_TOKEN: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN";

const STARTUP: Duration = Duration::from_secs(50);
const ANSWER: Duration = Duration::from_secs(10);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Served {
    child: Child,
    port: u16,
    stderr: mpsc::Receiver<String>,
}

impl Served {
    fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }

    fn stop(mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.stderr
            .recv_timeout(ANSWER)
            .expect("stderr is read to its end once the run stops")
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Stopped = (Option<i32>, String);

/// `run PORCH --environment LAPTOP --port 0` with `arguments` after it and `variables` set.
fn start(arguments: &[&str], variables: &[(&str, &str)]) -> Result<Served, Stopped> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command
        .current_dir(root())
        .args(["run", PORCH, "--environment", LAPTOP, "--port", "0"])
        .args(arguments);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CLOUDSPEC_ESS_") {
            command.env_remove(name);
        }
    }
    let mut child = command
        .envs(variables.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("b10x-spindle starts");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let (printed, stderr_read) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        let _ = printed.send(text);
    });
    let stdout = child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let Ok(line) = receiver.recv_timeout(STARTUP) else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("run printed no line within {STARTUP:?}");
    };
    if line.is_empty() {
        let status = child.wait().expect("the run is reaped");
        let stderr = stderr_read
            .recv_timeout(ANSWER)
            .expect("stderr is read to its end");
        return Err((status.code(), stderr));
    }
    let ready: Value = serde_json::from_str(&line)
        .unwrap_or_else(|error| panic!("run's first line {line:?} is not JSON ({error})"));
    let port = ready["listening"]
        .as_str()
        .and_then(|address| address.parse::<SocketAddr>().ok())
        .map(|address| address.port())
        .unwrap_or_else(|| panic!("run's first line names no address: {ready}"));
    Ok(Served {
        child,
        port,
        stderr: stderr_read,
    })
}

fn stopping(arguments: &[&str], variables: &[(&str, &str)]) -> Stopped {
    match start(arguments, variables) {
        Ok(served) => {
            let stderr = served.stop();
            panic!("run listened where it must stop; stderr: {stderr}")
        }
        Err(stopped) => stopped,
    }
}

fn get(address: SocketAddr, path: &str, headers: &[(&str, &str)]) -> u16 {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{extra}\r\n"
    )
    .expect("the request is written");
    let mut answer = String::new();
    stream
        .read_to_string(&mut answer)
        .expect("the answer is read before the timeout");
    answer
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {answer:?}"))
}

/// An empty `CLOUDSPEC_ESS_CALLER_HEADER` is a value (D1) and is refused, as
/// `--trusted-caller-header ''` is. The refusal must be about the caller's header: before this
/// unit it read "`` is no HTTP header name for the caller"; with it, `SurfaceError::Header`'s text
/// takes an empty caller header for "a surface proving no caller" and blames
/// `Spindle-Proxy-Secret`, which the operator never gave.
#[test]
fn an_empty_caller_header_variable_is_refused_as_the_callers_header() {
    let (code, stderr) = stopping(&[], &[(CALLER, ""), (TRUSTED_TOKEN, TOKEN)]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        !stderr.contains("for the proxy's secret"),
        "the refusal of an empty caller header blames the proxy's secret header: {stderr}"
    );
}

/// D3: `SurfaceError::Header` "carries the configured secret header beside the refused name". A
/// caller header spelled `Spindle-Proxy-Secret` beside `CLOUDSPEC_ESS_SECRET_HEADER=X-Proxy-Token`
/// is refused (accepted by D3); the refusal names `Spindle-Proxy-Secret` as the secret header
/// rather than the one configured.
#[test]
fn a_caller_header_spelled_the_default_names_the_configured_secret_header() {
    let (code, stderr) = stopping(
        &[],
        &[
            (CALLER, DEFAULT_SECRET_HEADER),
            (SECRET_HEADER, NAMED),
            (TRUSTED_TOKEN, TOKEN),
        ],
    );
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains(NAMED),
        "the refusal names the configured secret header {NAMED}: {stderr}"
    );
}

/// A secret header no proxy can forward (a hop-by-hop header, RFC 9110 §7.6.1) or one the
/// listener reads as framing is accepted at start, so every request is refused afterwards and
/// nothing tells the operator why. The flag's check (D3) refuses a name that is no field name or
/// is the caller's header; these are field names.
#[test]
fn a_secret_header_no_proxy_can_carry_exits_1() {
    for named in ["Connection", "Transfer-Encoding", "Content-Length", "Host"] {
        let (code, stderr) = stopping(
            &[],
            &[
                (CALLER, CALLER_HEADER),
                (SECRET_HEADER, named),
                (TRUSTED_TOKEN, TOKEN),
            ],
        );
        assert_eq!(code, Some(1), "{named}: {stderr}");
    }
}

/// Guard: the run's own routes and the startup line follow the configured secret header (D3:
/// `unproxied` and the startup line pass or name it). No case of the unit asserts either with a
/// header other than the default.
#[test]
fn a_configured_secret_header_guards_the_run_routes_and_is_named_at_start() {
    let served = start(
        &[],
        &[
            (CALLER, CALLER_HEADER),
            (SECRET_HEADER, NAMED),
            (TRUSTED_TOKEN, TOKEN),
        ],
    )
    .unwrap_or_else(|stopped| panic!("run stopped before listening: {stopped:?}"));
    assert_eq!(
        get(served.address(), "/__spindle/seed", &[(NAMED, TOKEN)]),
        200,
        "the secret in {NAMED}"
    );
    assert_eq!(
        get(
            served.address(),
            "/__spindle/seed",
            &[(DEFAULT_SECRET_HEADER, TOKEN)]
        ),
        403,
        "the secret in {DEFAULT_SECRET_HEADER} beside a configured header"
    );
    let stderr = served.stop();
    let line = stderr
        .lines()
        .find(|line| line.contains("--trusted-caller-header"))
        .unwrap_or_else(|| panic!("a startup line on the trusted caller: {stderr}"));
    assert!(line.contains(NAMED), "{line}");
    assert!(!line.contains(DEFAULT_SECRET_HEADER), "{line}");
    assert!(!stderr.contains(TOKEN), "{stderr}");
}
