//! `b10x-spindle deploy`: the control process as the binary runs it, with the observe UI it
//! carries.
//!
//! The process a test starts is held by a guard that stops it when dropped, so a failing
//! assertion never leaves it, or the instances it launched, running; every wait has a hard bound.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

/// How long `deploy` may take to place, launch and print where it listens.
const STARTUP: Duration = Duration::from_secs(60);
/// How long one request may take.
const ANSWER: Duration = Duration::from_secs(10);
/// How long `deploy` may take to stop its instances and exit after SIGTERM.
const EXIT: Duration = Duration::from_secs(30);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// Stops the process with SIGTERM when dropped, and SIGKILL if it does not exit in time.
struct Running(Child);

impl Running {
    fn terminate(&mut self) -> Option<std::process::ExitStatus> {
        let pid = rustix::process::Pid::from_child(&self.0);
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        let deadline = std::time::Instant::now() + EXIT;
        while std::time::Instant::now() < deadline {
            if let Ok(Some(status)) = self.0.try_wait() {
                return Some(status);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.kill();
        self.0.wait().ok();
        None
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            self.terminate();
        }
    }
}

fn get(address: SocketAddr, path: &str) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(address).expect("deploy listens");
    stream.set_read_timeout(Some(ANSWER)).expect("a timeout");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        address.port()
    )
    .expect("the request is sent");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("the answer is read");
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("a head");
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("a status");
    (status, raw[split + 4..].to_vec())
}

#[test]
fn the_ui_is_served_from_the_binary() {
    let dist = root().join("ui/dist");
    let index = std::fs::read_to_string(dist.join("index.html")).unwrap_or_else(|error| {
        panic!(
            "ui/dist/index.html: {error}; the UI is built before cargo (task check:ui, pnpm build \
             in ui/)"
        )
    });
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .current_dir(tmp.path())
        .env_clear()
        .env("PATH", "")
        .env("TMPDIR", std::env::temp_dir())
        .arg("deploy")
        .arg(root().join("examples/rally/ess"))
        .arg("--environment")
        .arg(root().join("examples/environments/laptop-processes.toml"))
        .arg("--placement")
        .arg(root().join("examples/placements/rally-processes.toml"))
        .arg("--port")
        .arg("0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("deploy starts");
    let mut running = Running(child);
    let stdout = running.0.stdout.take().expect("stdout");
    let (lines, received) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                return;
            }
        }
    });
    let first = received.recv_timeout(STARTUP).unwrap_or_else(|_| {
        let status = running.terminate();
        let mut stderr = String::new();
        if let Some(mut pipe) = running.0.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        panic!("deploy printed nothing within {STARTUP:?} ({status:?}):\n{stderr}")
    });
    let printed: Value = serde_json::from_str(&first).expect("deploy prints JSON");
    let address: SocketAddr = printed["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("no address in {printed}"));
    let url = printed["url"].as_str().expect("a URL");
    let token = url
        .split_once("?t=")
        .map(|(_, token)| token.to_owned())
        .expect("the URL carries the token");
    assert_eq!(url, format!("http://{address}/?t={token}"));

    let (status, body) = get(address, &format!("/?t={token}"));
    assert_eq!(status, 200);
    let served = String::from_utf8(body).expect("the index is UTF-8");
    let mut assets = Vec::new();
    for reference in index.split("\"./assets/").skip(1) {
        let name = reference.split('"').next().expect("a closing quote");
        assets.push(name.to_owned());
    }
    assert!(!assets.is_empty(), "the built index names no asset");
    let mut expected = index.clone();
    for name in &assets {
        expected = expected.replace(
            &format!("\"./assets/{name}\""),
            &format!("\"./assets/{name}?t={token}\""),
        );
    }
    assert_eq!(
        served, expected,
        "the built index.html, its assets carrying the token"
    );
    for name in &assets {
        let (status, body) = get(address, &format!("/assets/{name}?t={token}"));
        assert_eq!(status, 200, "{name}");
        assert_eq!(
            body,
            std::fs::read(dist.join("assets").join(name)).expect("the asset"),
            "{name}"
        );
        let (status, _) = get(address, &format!("/assets/{name}"));
        assert!((400..500).contains(&status), "{name} without the token");
    }
    let (status, _) = get(address, "/");
    assert!((400..500).contains(&status), "the index without the token");

    let status = running.terminate().expect("deploy exits on SIGTERM");
    assert_eq!(status.code(), Some(143), "{status:?}");
}

/// How long each wait of the cases of `story:deploy-launches-any-model` may take: `deploy`
/// printing where it listens, every instance running, every instance's first sample, an ingress
/// answering.
const WITHIN: Duration = Duration::from_secs(20);

/// A `deploy` serving, its stderr collected for a failing case's message.
struct Deployed {
    running: Running,
    address: SocketAddr,
    token: String,
    stderr: std::sync::Arc<std::sync::Mutex<String>>,
}

impl Deployed {
    /// `GET path` with the token.
    fn get(&self, path: &str) -> (u16, String) {
        let separator = if path.contains('?') { '&' } else { '?' };
        let (status, body) = get(self.address, &format!("{path}{separator}t={}", self.token));
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    fn stderr(&self) -> String {
        self.stderr
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    /// The pids whose parent is `deploy`, read from `/proc`: the instances it launched.
    fn children(&self) -> Vec<u32> {
        let parent = self.running.0.id();
        let mut found = Vec::new();
        for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            let Some((_, rest)) = stat.rsplit_once(')') else {
                continue;
            };
            let ppid = rest.split_whitespace().nth(1).and_then(|p| p.parse().ok());
            if ppid == Some(parent) {
                found.push(pid);
            }
        }
        found
    }

    /// Waits within [`WITHIN`] until `/api/deployment` lists exactly `instances`, each
    /// `Running`, and then until `/api/stream` has carried a `sample` from each one.
    ///
    /// The samples are read from the stream, not from `/__spindle/metrics`: that page writes only
    /// the series an instance has counted, so an instance that has run nothing yet (`shelf`
    /// before a note is written, a rally player before a match is opened) sends its samples and
    /// has no series there.
    fn until_running_and_sampled(&self, instances: &[&str]) {
        let deadline = std::time::Instant::now() + WITHIN;
        self.until_running(instances, deadline);
        let mut stream = TcpStream::connect(self.address).expect("deploy listens");
        write!(
            stream,
            "GET /api/stream?t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            self.token,
            self.address.port()
        )
        .expect("the stream is asked for");
        let mut lines = BufReader::new(stream);
        let mut unsampled: Vec<&str> = instances.to_vec();
        let mut event = String::new();
        let mut line = String::new();
        while !unsampled.is_empty() {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            assert!(
                !left.is_zero(),
                "within {WITHIN:?} /api/stream carried no sample from {unsampled:?}; deploy's \
                 stderr:\n{}",
                self.stderr()
            );
            lines
                .get_ref()
                .set_read_timeout(Some(left))
                .expect("a timeout");
            line.clear();
            match lines.read_line(&mut line) {
                Ok(0) => panic!("the stream ended; deploy's stderr:\n{}", self.stderr()),
                Ok(_) => {}
                Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock) => continue,
                Err(error) if matches!(error.kind(), std::io::ErrorKind::TimedOut) => continue,
                Err(error) => panic!("reading the stream: {error}"),
            }
            let line = line.trim_end();
            if let Some(name) = line.strip_prefix("event: ") {
                name.clone_into(&mut event);
            } else if let Some(data) = line.strip_prefix("data: ")
                && event == "sample"
            {
                let sample: Value = serde_json::from_str(data).expect("a sample is JSON");
                unsampled.retain(|id| sample["instance_id"] != *id);
            }
        }
    }

    /// Waits until `deadline` for `/__spindle/metrics` to carry a series labelled
    /// `placement="<instance>"`.
    fn until_counted(&self, instance: &str, deadline: std::time::Instant) {
        loop {
            let (status, metrics) = self.get("/__spindle/metrics");
            if status == 200 && metrics.contains(&format!("placement=\"{instance}\"")) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "within {WITHIN:?} /__spindle/metrics ({status}) carries no series of \
                 {instance}:\n{metrics}\ndeploy's stderr:\n{}",
                self.stderr()
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Waits until `deadline` for `/api/deployment` to list exactly `instances`, each `Running`.
    fn until_running(&self, instances: &[&str], deadline: std::time::Instant) {
        loop {
            let (status, body) = self.get("/api/deployment");
            let states: Vec<(String, String)> = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|deployment| deployment["instances"].as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(|instance| {
                    (
                        instance["instance_id"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned(),
                        instance["state"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            let running = status == 200
                && states.len() == instances.len()
                && instances.iter().all(|id| {
                    states
                        .iter()
                        .any(|(listed, state)| listed == id && state == "Running")
                });
            if running {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "within {WITHIN:?}: /api/deployment answered {status} with states {states:?}; \
                 deploy's stderr:\n{}",
                self.stderr()
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Starts `deploy` as `the_ui_is_served_from_the_binary` does, on port 0, and waits within
/// [`WITHIN`] for it to print where it listens.
fn deployed(spec: &Path, environment: &Path, placement: &Path, work: &Path) -> Deployed {
    let child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .current_dir(work)
        .env_clear()
        .env("PATH", "")
        .env("TMPDIR", std::env::temp_dir())
        .arg("deploy")
        .arg(spec)
        .arg("--environment")
        .arg(environment)
        .arg("--placement")
        .arg(placement)
        .arg("--port")
        .arg("0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("deploy starts");
    let mut running = Running(child);
    let stdout = running.0.stdout.take().expect("stdout");
    let (lines, received) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                return;
            }
        }
    });
    let stderr = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let pipe = running.0.stderr.take().expect("stderr");
    let collected = std::sync::Arc::clone(&stderr);
    std::thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            if let Ok(mut text) = collected.lock() {
                text.push_str(&line);
                text.push('\n');
            }
        }
    });
    let Ok(first) = received.recv_timeout(WITHIN) else {
        let status = running.terminate();
        std::thread::sleep(Duration::from_millis(100));
        let text = stderr.lock().map(|text| text.clone()).unwrap_or_default();
        panic!("deploy printed nothing within {WITHIN:?} ({status:?}):\n{text}")
    };
    let printed: Value = serde_json::from_str(&first).expect("deploy prints JSON");
    let address: SocketAddr = printed["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("no address in {printed}"));
    let token = printed["url"]
        .as_str()
        .and_then(|url| url.split_once("?t="))
        .map(|(_, token)| token.to_owned())
        .unwrap_or_else(|| panic!("no token in {printed}"));
    Deployed {
        running,
        address,
        token,
        stderr,
    }
}

/// The arguments of `pid` after the program, read from `/proc/<pid>/cmdline`.
fn arguments(pid: u32) -> Vec<String> {
    std::fs::read(format!("/proc/{pid}/cmdline"))
        .map(|raw| {
            raw.split(|byte| *byte == 0)
                .filter(|argument| !argument.is_empty())
                .skip(1)
                .map(|argument| String::from_utf8_lossy(argument).into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// `notes`' `pad` and `shelf` on one `Process` target.
const NOTES_PLACEMENT: &str = r#"format = "spindle-placement/1"

[[targets]]
id = "host"
kind = "Process"
environment = "loopback"

[[instances]]
id = "pad-0"
component = "pad"
target = "host"

[[instances]]
id = "shelf-0"
component = "shelf"
target = "host"
"#;

/// `deploy_runs_a_second_specification` (D1): `deploy` runs a placement of the `notes` fixture,
/// each instance launched as `b10x-spindle run`.
#[test]
fn deploy_runs_a_second_specification() {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let placement = tmp.path().join("notes-processes.toml");
    std::fs::write(&placement, NOTES_PLACEMENT).expect("the placement is written");
    let fixtures = root().join("crates/spindle-control/tests/fixtures");
    let deployed = deployed(
        &fixtures.join("notes"),
        &fixtures.join("loopback.toml"),
        &placement,
        tmp.path(),
    );
    deployed.until_running_and_sampled(&["pad-0", "shelf-0"]);

    let deadline = std::time::Instant::now() + WITHIN;
    loop {
        let (status, body) = deployed.get("/api/views/pad/notes.pad.AllNotes");
        if status == 200 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "AllNotes answered {status} {body:?} for {WITHIN:?}; deploy's stderr:\n{}",
            deployed.stderr()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    // The read is counted on pad, which sends it with its next sample; shelf counts nothing
    // until a note is written, which nothing here does.
    deployed.until_counted("pad-0", std::time::Instant::now() + WITHIN);

    let children = deployed.children();
    assert_eq!(children.len(), 2, "deploy launched {children:?}");
    for pid in children {
        let arguments = arguments(pid);
        assert_eq!(
            arguments.first().map(String::as_str),
            Some("run"),
            "instance {pid} was launched with {arguments:?}"
        );
    }
}

/// `rally_still_deploys` (D1, D2): the three rally instances run and send samples, and no match
/// `rally` is opened by the table: under `run --component` only a `rally.table.OpenMatch` at its
/// ingress opens one, and each tick before it is refused.
#[test]
fn rally_still_deploys() {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let instances = [
        "rally-table-0",
        "rally-player-west-0",
        "rally-player-east-0",
    ];
    let deployed = deployed(
        &root().join("examples/rally/ess"),
        &root().join("examples/environments/laptop-processes.toml"),
        &root().join("examples/placements/rally-processes.toml"),
        tmp.path(),
    );
    deployed.until_running_and_sampled(&instances);
    // The table's ticks are counted, refused, from the first one; the players count nothing
    // until a match is opened.
    deployed.until_counted("rally-table-0", std::time::Instant::now() + WITHIN);
    std::thread::sleep(Duration::from_secs(2));

    let (status, body) = deployed.get("/api/views/rally-table/rally.table.MatchState");
    assert_eq!(
        status,
        200,
        "MatchState answered {body:?}; deploy's stderr:\n{}",
        deployed.stderr()
    );
    let answer: Value =
        serde_json::from_str(&body).unwrap_or_else(|error| panic!("{body:?}: {error}"));
    fn holds_rally(value: &Value) -> bool {
        match value {
            Value::Object(fields) => {
                fields.get("match_id") == Some(&Value::from("rally"))
                    || fields.values().any(holds_rally)
            }
            Value::Array(items) => items.iter().any(holds_rally),
            _ => false,
        }
    }
    assert!(
        !holds_rally(&answer),
        "the table opened the match rally itself: {answer}"
    );

    let placement =
        std::fs::read_to_string(root().join("examples/placements/rally-processes.toml"))
            .expect("the placement");
    assert_eq!(
        placement
            .matches("host_context_match_id = \"rally\"")
            .count(),
        1,
        "only rally-table-0 carries the setting:\n{placement}"
    );
    let table = placement
        .split("[[instances]]")
        .find(|block| block.contains("id = \"rally-table-0\""))
        .expect("rally-table-0 is placed");
    assert!(
        table.contains("settings = { host_context_match_id = \"rally\" }"),
        "rally-table-0 carries the setting:\n{table}"
    );
}

/// `deploy_help_names_run` (D1): the help names the `run` launch and which external causes an
/// instance answers.
#[test]
fn deploy_help_names_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .args(["deploy", "--help"])
        .stdin(Stdio::null())
        .output()
        .expect("deploy --help runs");
    assert!(output.status.success(), "{output:?}");
    let help = String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for wanted in [
        "`b10x-spindle run <spec> --environment <file>`",
        "answers only the external causes the environment binds to an `[http.<name>]` call",
    ] {
        assert!(help.contains(wanted), "the help lacks {wanted:?}:\n{help}");
    }
    assert!(
        !help.contains("`b10x-spindle play <spec>"),
        "the help still names play:\n{help}"
    );
}
