//! `story:run-reads-cloudspec-environment`: a served `run` takes the `CLOUDSPEC_ESS_*` variables
//! cloudspec's generated Kubernetes manifests set as the defaults of its flags, a flag given on the
//! command line winning; the trusted proxy's secret arrives as `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN`,
//! and a variable `run` does not act on is named in one stderr line.
//!
//! Each case starts `b10x-spindle run` with the variables set on its own child, every other
//! `CLOUDSPEC_ESS_*` variable of the test's environment removed from it. A case that runs a
//! command serves `tests/fixtures/trusted-caller` (system `porch`, actor `Member`), since rally
//! declares no actor and so no caller header proves one of its callers.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

const PORCH: &str = "crates/spindle-cli/tests/fixtures/trusted-caller";
const RALLY: &str = "examples/rally/ess";
const LAPTOP: &str = "examples/environments/laptop.toml";
const COMPONENT: &str = "front";
const CALLER_HEADER: &str = "X-Spindle-Caller";
const DEFAULT_SECRET_HEADER: &str = "Spindle-Proxy-Secret";
const TOKEN: &str = "Zq7vTk3xWm9pRb2c";
const FILE_SECRET: &str = "Hn4dLs8eQy6uVf1g";
const MEMBER: &str = "porch.visit.Member";
const RECORD: &str = "porch.visit.RecordVisit";
const PERSON: &str = "0f1e2d3c-4b5a-4968-8776-a5b4c3d2e1f0";

const SYSTEM_DIR: &str = "CLOUDSPEC_ESS_SYSTEM_DIR";
const PORT: &str = "CLOUDSPEC_ESS_PORT";
const CALLER: &str = "CLOUDSPEC_ESS_CALLER_HEADER";
const SECRET_HEADER: &str = "CLOUDSPEC_ESS_SECRET_HEADER";
const TRUSTED_TOKEN: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN";
const SYSTEM: &str = "CLOUDSPEC_ESS_SYSTEM";
const DOMAIN: &str = "CLOUDSPEC_ESS_DOMAIN";
const SINGLE_HEADER: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER";

/// How long `run` may take to print its first line or to end.
const STARTUP: Duration = Duration::from_secs(50);
/// How long one exchange may take.
const ANSWER: Duration = Duration::from_secs(10);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A port nothing listens on at the moment it is asked for.
fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .expect("a loopback port")
        .port()
}

/// The method and path the porch fixture's surface puts `operation` at.
fn route(operation: &str) -> (String, String) {
    let ir = spindle_spec::load(&root().join(PORCH))
        .expect("the trusted-caller fixture compiles")
        .ir;
    let surface = spindle_ingress::Surface::new(&ir, &[COMPONENT.to_owned()], None)
        .expect("the fixture's surface is routed");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == operation)
        .unwrap_or_else(|| panic!("a route for {operation}"));
    (route.method.as_str().to_uppercase(), route.path.clone())
}

/// `b10x-spindle` with `arguments`, `variables` set and every other `CLOUDSPEC_ESS_*` variable
/// removed.
fn spindle(arguments: &[&str], variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command.current_dir(root()).args(arguments);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CLOUDSPEC_ESS_") {
            command.env_remove(name);
        }
    }
    command.envs(variables.iter().copied());
    command
}

/// A running `b10x-spindle run` serving HTTP; stopped when dropped.
struct Served {
    child: Child,
    /// The port the start line names.
    port: u16,
    stderr: mpsc::Receiver<String>,
}

impl Served {
    /// The address to reach the listener at, over loopback.
    fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }

    /// Stops the run and answers everything it printed on stderr.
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

/// A run that stopped without listening: its exit code, stdout and stderr.
type Stopped = (Option<i32>, String, String);

/// `run` with `arguments` after it and `variables` set; `Err` for a run that stopped without
/// printing its start line.
fn start(arguments: &[&str], variables: &[(&str, &str)]) -> Result<Served, Stopped> {
    let mut all = vec!["run"];
    all.extend_from_slice(arguments);
    let mut child = spindle(&all, variables)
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
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let mut rest = String::new();
        if line.is_empty() {
            let _ = reader.read_to_string(&mut rest);
        }
        let _ = sender.send((line, rest));
    });
    let Ok((line, rest)) = receiver.recv_timeout(STARTUP) else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("run printed no line within {STARTUP:?}");
    };
    if line.is_empty() {
        let status = child.wait().expect("the run is reaped");
        let stderr = stderr_read
            .recv_timeout(ANSWER)
            .expect("stderr is read to its end");
        return Err((status.code(), rest, stderr));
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

/// [`start`] for a run that must serve.
fn serving(arguments: &[&str], variables: &[(&str, &str)]) -> Served {
    start(arguments, variables)
        .unwrap_or_else(|stopped| panic!("run stopped before listening: {stopped:?}"))
}

/// [`start`] for a run that must stop before listening.
fn stopping(arguments: &[&str], variables: &[(&str, &str)]) -> Stopped {
    match start(arguments, variables) {
        Ok(served) => {
            let stderr = served.stop();
            panic!("run listened where it must stop; stderr: {stderr}")
        }
        Err(stopped) => stopped,
    }
}

/// The variables a generated deployment sets, the port `port`: the porch fixture, the caller
/// header and the token.
fn deployment(port: &str) -> Vec<(&'static str, String)> {
    vec![
        (SYSTEM_DIR, PORCH.to_owned()),
        (PORT, port.to_owned()),
        (CALLER, CALLER_HEADER.to_owned()),
        (TRUSTED_TOKEN, TOKEN.to_owned()),
        (SYSTEM, "porch".to_owned()),
    ]
}

fn borrowed<'a>(variables: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    variables
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect()
}

/// One HTTP/1.1 exchange on its own connection: the status and the body.
fn exchange(
    address: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&Value>,
) -> (u16, String) {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    let body = body.map(Value::to_string).unwrap_or_default();
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{extra}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .expect("the answer is read before the timeout");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("an answer with a head: {answer:?}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    (status, body.to_owned())
}

/// `RecordVisit` for a member, with the caller header and `secret` in `secret_header`.
fn record(served: &Served, secret_header: &str, secret: &str, visit: &str) -> (u16, String) {
    let (method, path) = route(RECORD);
    let proof = json!({"actor": MEMBER, "caller": {"person_id": PERSON}}).to_string();
    exchange(
        served.address(),
        &method,
        &path,
        &[(CALLER_HEADER, &proof), (secret_header, secret)],
        Some(&json!({"visit_id": visit})),
    )
}

fn not_proven(body: &str) -> bool {
    serde_json::from_str::<Value>(body).ok()
        == Some(json!({"refused": "not granted", "actor": null}))
}

#[test]
fn a_generated_deployment_environment_serves_the_run() {
    let port = free_port();
    let variables = deployment(&port.to_string());
    let served = serving(&["--environment", LAPTOP], &borrowed(&variables));
    assert_eq!(served.port, port, "the start line names CLOUDSPEC_ESS_PORT");
    let (status, body) = exchange(
        served.address(),
        "GET",
        "/__spindle/seed",
        &[(DEFAULT_SECRET_HEADER, TOKEN)],
        None,
    );
    assert_eq!(status, 200, "the token is the proxy's secret: {body}");
    let (status, body) = exchange(served.address(), "GET", "/__spindle/seed", &[], None);
    assert_eq!(status, 403, "without the secret: {body}");
    let (status, body) = record(
        &served,
        DEFAULT_SECRET_HEADER,
        TOKEN,
        "5b2d8f14-3c6a-4e7b-9d1f-2a3b4c5d6e7f",
    );
    assert_eq!(
        status, 202,
        "a command with the caller header and the secret runs: {body}"
    );
}

#[test]
fn a_generated_deployment_answers_the_probe_aliases() {
    let variables = deployment(&free_port().to_string());
    let served = serving(&["--environment", LAPTOP], &borrowed(&variables));
    for path in ["/livez", "/readyz"] {
        let (status, body) = exchange(served.address(), "GET", path, &[], None);
        assert_eq!(status, 200, "GET {path} with no header: {body}");
    }
}

#[test]
fn the_secret_header_is_the_one_named() {
    let mut variables = deployment(&free_port().to_string());
    variables.push((SECRET_HEADER, "X-Proxy-Token".to_owned()));
    let served = serving(&["--environment", LAPTOP], &borrowed(&variables));
    let (status, body) = record(
        &served,
        "X-Proxy-Token",
        TOKEN,
        "5b2d8f14-3c6a-4e7b-9d1f-2a3b4c5d6e7f",
    );
    assert_eq!(status, 202, "the secret in the header named: {body}");
    let (status, body) = record(
        &served,
        DEFAULT_SECRET_HEADER,
        TOKEN,
        "7c1a2b3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
    );
    assert_eq!(status, 403, "the secret in the default header: {body}");
    assert!(not_proven(&body), "{body}");
}

/// A directory holding a secret file with `contents`, and the file's path.
fn secret_file(contents: &str) -> (tempfile::TempDir, String) {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temporary directory");
    let path = directory.path().join("proxy-secret");
    std::fs::write(&path, contents).expect("the secret file is written");
    let path = path.to_str().expect("a UTF-8 path").to_owned();
    (directory, path)
}

#[test]
fn a_secret_header_that_names_the_caller_header_exits_1() {
    let (_directory, file) = secret_file(&format!("{FILE_SECRET}\n"));
    for named in ["x-spindle-CALLER", "X Token"] {
        let (code, stdout, stderr) = stopping(
            &[
                PORCH,
                "--environment",
                LAPTOP,
                "--trusted-caller-header",
                CALLER_HEADER,
                "--trusted-caller-secret",
                &file,
                "--trusted-caller-secret-header",
                named,
            ],
            &[],
        );
        assert_eq!(
            code,
            Some(1),
            "{named:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
        for flag in ["--trusted-caller-secret-header", "--trusted-caller-header"] {
            assert!(stderr.contains(flag), "{named:?} names {flag}: {stderr}");
        }
    }
}

#[test]
fn a_flag_wins_where_the_variables_start_the_run() {
    let (first, second) = (free_port(), free_port());
    let (_directory, file) = secret_file(&format!("{FILE_SECRET}\n"));
    let variables = deployment(&first.to_string());
    let second_text = second.to_string();
    let served = serving(
        &[
            "--environment",
            LAPTOP,
            "--port",
            &second_text,
            "--trusted-caller-secret",
            &file,
        ],
        &borrowed(&variables),
    );
    assert_eq!(served.port, second, "--port wins over CLOUDSPEC_ESS_PORT");
    let (status, body) = record(
        &served,
        DEFAULT_SECRET_HEADER,
        FILE_SECRET,
        "5b2d8f14-3c6a-4e7b-9d1f-2a3b4c5d6e7f",
    );
    assert_eq!(status, 202, "the file's secret is answered: {body}");
    let (status, body) = record(
        &served,
        DEFAULT_SECRET_HEADER,
        TOKEN,
        "7c1a2b3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
    );
    assert_eq!(
        status, 403,
        "the token is not the secret beside the file: {body}"
    );
}

#[test]
fn a_flag_wins_over_its_variable() {
    let (first, second) = (free_port(), free_port());
    let first_text = first.to_string();
    let second_text = second.to_string();
    let served = serving(
        &[RALLY, "--environment", LAPTOP, "--port", &second_text],
        &[(PORT, &first_text)],
    );
    assert_eq!(served.port, second, "--port wins over CLOUDSPEC_ESS_PORT");
}

#[test]
fn the_token_is_checked_as_the_secret_file_is() {
    for token in ["", "Wq5r Yt8k"] {
        let (code, stdout, stderr) = stopping(
            &[PORCH, "--environment", LAPTOP],
            &[(CALLER, CALLER_HEADER), (TRUSTED_TOKEN, token)],
        );
        assert_eq!(
            code,
            Some(1),
            "{token:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(stderr.contains(TRUSTED_TOKEN), "{token:?}: {stderr}");
        for part in token.split(' ').filter(|part| !part.is_empty()) {
            assert!(!stderr.contains(part), "the token is not printed: {stderr}");
        }
    }
}

#[test]
fn the_token_without_a_caller_header_exits_1() {
    let (code, stdout, stderr) =
        stopping(&[PORCH, "--environment", LAPTOP], &[(TRUSTED_TOKEN, TOKEN)]);
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stderr.contains(TRUSTED_TOKEN), "{stderr}");
    assert!(stderr.contains("--trusted-caller-header"), "{stderr}");
}

/// The one line of `stderr` naming a `CLOUDSPEC_ESS_*` variable `run` does not act on.
fn unacted_lines(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|line| line.contains("not act on"))
        .collect()
}

#[test]
fn the_single_header_variable_alone_exits_1() {
    let (code, stdout, stderr) = stopping(
        &[PORCH, "--environment", LAPTOP],
        &[(SINGLE_HEADER, "X-Proxy-Secret"), (TRUSTED_TOKEN, TOKEN)],
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stderr.contains(SINGLE_HEADER), "{stderr}");
    assert!(stderr.contains(CALLER), "{stderr}");
    assert!(!stderr.contains(TOKEN), "{stderr}");

    let served = serving(
        &[PORCH, "--environment", LAPTOP],
        &[
            (SINGLE_HEADER, "X-Proxy-Secret"),
            (CALLER, CALLER_HEADER),
            (TRUSTED_TOKEN, TOKEN),
        ],
    );
    let stderr = served.stop();
    let lines = unacted_lines(&stderr);
    assert_eq!(lines.len(), 1, "one line names it: {stderr}");
    assert!(lines[0].contains(SINGLE_HEADER), "{stderr}");
    assert!(!lines[0].contains("X-Proxy-Secret"), "no value: {stderr}");
}

#[test]
fn the_startup_line_names_the_variable_not_the_secret() {
    let variables = deployment(&free_port().to_string());
    let served = serving(&["--environment", LAPTOP], &borrowed(&variables));
    let stderr = served.stop();
    let line = stderr
        .lines()
        .find(|line| line.contains("--trusted-caller-header"))
        .unwrap_or_else(|| panic!("a startup line on the trusted caller: {stderr}"));
    assert!(line.contains(TRUSTED_TOKEN), "{line}");
    assert!(line.contains(DEFAULT_SECRET_HEADER), "{line}");
    for start in 0..=TOKEN.len() - 5 {
        let part = &TOKEN[start..start + 5];
        assert!(
            !stderr.contains(part),
            "no part of the token, {part:?}: {stderr}"
        );
    }
}

#[test]
fn a_token_admits_an_address_off_loopback() {
    let served = serving(
        &[
            PORCH,
            "--environment",
            LAPTOP,
            "--address",
            "0.0.0.0",
            "--port",
            "0",
        ],
        &[(CALLER, CALLER_HEADER), (TRUSTED_TOKEN, TOKEN)],
    );
    let (status, body) = exchange(
        served.address(),
        "GET",
        "/__spindle/seed",
        &[(DEFAULT_SECRET_HEADER, TOKEN)],
        None,
    );
    assert_eq!(status, 200, "{body}");
    drop(served);
    let (code, stdout, stderr) = stopping(
        &[
            PORCH,
            "--environment",
            LAPTOP,
            "--address",
            "0.0.0.0",
            "--port",
            "0",
        ],
        &[(CALLER, CALLER_HEADER)],
    );
    assert_eq!(code, Some(2), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stderr.contains("--trusted-caller-secret"), "{stderr}");
}

#[test]
fn the_variables_run_does_not_act_on_are_named_once() {
    let served = serving(
        &[RALLY, "--environment", LAPTOP, "--port", "0"],
        &[
            (SYSTEM, "other"),
            (DOMAIN, "table"),
            ("CLOUDSPEC_ESS_ZONE", "a"),
            ("CLOUDSPEC_ESS_AREA", "b"),
        ],
    );
    let (status, body) = exchange(served.address(), "GET", "/__spindle/seed", &[], None);
    assert_eq!(status, 200, "the run serves rally: {body}");
    let stderr = served.stop();
    let lines = unacted_lines(&stderr);
    assert_eq!(lines.len(), 1, "one line: {stderr}");
    let line = lines[0];
    let positions: Vec<usize> = [
        "CLOUDSPEC_ESS_AREA",
        "CLOUDSPEC_ESS_DOMAIN",
        "CLOUDSPEC_ESS_SYSTEM",
        "CLOUDSPEC_ESS_ZONE",
    ]
    .iter()
    .map(|name| {
        line.find(name)
            .unwrap_or_else(|| panic!("{name} is named: {line}"))
    })
    .collect();
    assert!(positions.is_sorted(), "sorted: {line}");
    for value in ["other", "table"] {
        assert!(!line.contains(value), "no value, {value:?}: {line}");
    }
}

#[test]
fn a_variable_counts_as_its_flag_for_conflicts() {
    let (code, stdout, stderr) = stopping(
        &[RALLY, "--environment", LAPTOP, "--stdin"],
        &[(PORT, "8080")],
    );
    assert_eq!(code, Some(2), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stderr.contains("--port"), "{stderr}");
    // An empty variable is a value, refused as `--port ''` is (D1).
    let (code, stdout, stderr) = stopping(&[RALLY, "--environment", LAPTOP], &[(PORT, "")]);
    assert_eq!(code, Some(2), "stdout: {stdout}\nstderr: {stderr}");
    assert!(stderr.contains("--port"), "{stderr}");
}

/// The token stands for `--trusted-caller-secret`, which `--stdin`, `--scenario` and
/// `--component` refuse with exit 2: each refuses the token the same way, naming the variable and
/// the flag, before anything is loaded, and never prints the token.
#[test]
fn the_token_is_refused_where_the_secret_file_is() {
    for mode in [
        &["--stdin"][..],
        &["--scenario", "scenario.yaml"][..],
        &["--component", "rally-table"][..],
    ] {
        let mut arguments = vec![RALLY, "--environment", LAPTOP];
        arguments.extend_from_slice(mode);
        let (code, stdout, stderr) = stopping(&arguments, &[(TRUSTED_TOKEN, TOKEN)]);
        assert_eq!(
            code,
            Some(2),
            "{mode:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(stderr.contains(TRUSTED_TOKEN), "{mode:?}: {stderr}");
        assert!(stderr.contains(mode[0]), "{mode:?}: {stderr}");
        assert!(!stderr.contains(TOKEN), "{mode:?}: {stderr}");
    }
}

#[test]
fn the_run_help_names_each_variable() {
    let output = spindle(&["run", "--help"], &[])
        .output()
        .expect("b10x-spindle runs");
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8(output.stdout).expect("UTF-8 help");
    assert!(
        help.contains("--trusted-caller-secret-header <NAME>"),
        "the options list the new flag: {help}"
    );
    let (_, block) = help
        .split_once("Kubernetes environment (cloudspec)")
        .unwrap_or_else(|| panic!("the block: {help}"));
    let lines: Vec<&str> = block
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let expected = [
        (SYSTEM_DIR, "<SPEC>"),
        (PORT, "--port"),
        (CALLER, "--trusted-caller-header"),
        (SECRET_HEADER, "--trusted-caller-secret-header"),
        (
            TRUSTED_TOKEN,
            "the secret, in place of --trusted-caller-secret",
        ),
        (
            "CLOUDSPEC_ESS_STATE_DIR",
            "--state, where store.durable is bound to sqlite; empty exits 2",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS_URL",
            "the URL the events are posted to, the call cloudspec-events",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS",
            "the events: qualified names, comma-separated, or *",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS",
            "the call's timeout_ms, 1 to 30000; 2000 when unset",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS_CONSUMERS",
            "consumer names, in place of the three above",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS_<NAME>_URL",
            "as CLOUDSPEC_ESS_EVENTS_URL, the call cloudspec-events-<name>",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS_<NAME>_EVENTS",
            "as CLOUDSPEC_ESS_EVENTS, for that consumer",
        ),
        (
            "CLOUDSPEC_ESS_EVENTS_<NAME>_TIMEOUT_MS",
            "as CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS, for that consumer",
        ),
        (SYSTEM, "named on stderr"),
        (DOMAIN, "named on stderr"),
        (SINGLE_HEADER, "not read; exits 1 without a caller header"),
    ];
    assert_eq!(
        lines.len(),
        expected.len(),
        "the block ends the help: {block}"
    );
    for (line, (name, says)) in lines.iter().zip(expected) {
        let (named, rest) = line
            .split_once(' ')
            .unwrap_or_else(|| panic!("a name and what it does: {line:?}"));
        assert_eq!(named, name, "{block}");
        assert_eq!(rest.trim(), says, "{block}");
    }
}
