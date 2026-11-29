//! Adversary pass on wave 48 U2, `story:deploy-launches-any-model`: what a deployed
//! specification with an external cause does.
//!
//! The `deploy` help now says "An instance answers only the external causes the environment binds
//! to an `[http.<name>]` call; one whose component has a cause bound otherwise exits 1". The case
//! here deploys `served-http-cause`, whose one component's one external cause the environment
//! binds to an `[http.<name>]` call, and asserts the instance runs. Nothing in the unit's own
//! cases deploys a specification with an external cause.
//!
//! `deploy` is held by a guard that stops it when dropped, and every wait has a hard bound far
//! below the runner's 60 s kill.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long `deploy` may take to print where it listens, and the instance to run and send a
/// sample.
const WITHIN: Duration = Duration::from_secs(15);
/// How long one request may take.
const ANSWER: Duration = Duration::from_secs(5);
/// How long `deploy` may take to exit after SIGTERM.
const EXIT: Duration = Duration::from_secs(10);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

/// `deploy`, stopped with SIGTERM when dropped and killed if it does not exit in time.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(None)) {
            return;
        }
        let pid = rustix::process::Pid::from_child(&self.0);
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        let deadline = Instant::now() + EXIT;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.0.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn get(address: SocketAddr, path: &str) -> (u16, String) {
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
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").expect("a head");
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("a status");
    (status, body.to_owned())
}

/// The console of `instance`: `deploy`'s work directory is made in `TMPDIR`, which the case sets
/// to its own directory.
fn console(tmp: &Path, instance: &str) -> String {
    std::fs::read_dir(tmp)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("spindle-deploy-")
        })
        .filter_map(|entry| {
            std::fs::read_to_string(entry.path().join(format!("consoles/{instance}.log"))).ok()
        })
        .collect()
}

/// `examples/environments/laptop-processes.toml` (`channel = tcp`) with `served-http-cause`'s
/// one external cause bound to the call `approval-desk`. Nothing here sends `Ask`, so the call
/// is never made; its URL is the discard port on loopback.
fn environment() -> String {
    let base = std::fs::read_to_string(root().join("examples/environments/laptop-processes.toml"))
        .expect("the environment");
    let mut text = base
        .lines()
        .filter(|line| !line.starts_with("\"external.*\""))
        .collect::<Vec<_>>()
        .join("\n");
    text.push_str(
        "\n\"external.probe.approval.Ask.approved\" = [\"approval-desk\"]\n\
         \"external.*\" = [\"operator-prompt\"]\n\n[http.approval-desk]\nmethod = \"POST\"\n\
         url = \"http://127.0.0.1:9/decide\"\ntimeout_ms = 1000\n",
    );
    text
}

const PLACEMENT: &str = r#"format = "spindle-placement/1"

[[targets]]
id = "laptop"
kind = "Process"
environment = "laptop"

[[instances]]
id = "probe-0"
component = "probe"
target = "laptop"
"#;

/// The `deploy` help: "An instance answers only the external causes the environment binds to an
/// `[http.<name>]` call". `probe`, whose one cause is bound to such a call, is deployed: it must
/// stay `Running` and send a sample, not exit at start refusing the cause.
#[test]
fn a_deployed_instance_whose_cause_is_bound_to_a_call_runs() {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment_file = tmp.path().join("http-cause.toml");
    std::fs::write(&environment_file, environment()).expect("the environment is written");
    let placement = tmp.path().join("probe-processes.toml");
    std::fs::write(&placement, PLACEMENT).expect("the placement is written");

    let child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .current_dir(tmp.path())
        .env_clear()
        .env("PATH", "")
        .env("TMPDIR", tmp.path())
        .arg("deploy")
        .arg(root().join("crates/spindle-cli/tests/fixtures/served-http-cause"))
        .arg("--environment")
        .arg(&environment_file)
        .arg("--placement")
        .arg(&placement)
        .arg("--port")
        .arg("0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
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
    let first = received
        .recv_timeout(WITHIN)
        .unwrap_or_else(|_| panic!("deploy printed nothing within {WITHIN:?}"));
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

    // Running and sampled: a sample is sent only once the instance is admitted, after its
    // external causes are checked (`component.rs`, `admit` before `link`).
    let deadline = Instant::now() + WITHIN;
    loop {
        let (status, body) = get(address, &format!("/api/deployment?t={token}"));
        let state = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|deployment| {
                deployment["instances"]
                    .as_array()?
                    .iter()
                    .find(|instance| instance["instance_id"] == "probe-0")
                    .map(|instance| instance["state"].as_str().unwrap_or_default().to_owned())
            })
            .unwrap_or_default();
        assert_ne!(
            state,
            "Exited",
            "probe-0, whose one external cause the environment binds to [http.approval-desk], \
             exited; its console:\n{}",
            console(tmp.path(), "probe-0")
        );
        if status == 200 && state == "Running" && sampled(address, &token) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "within {WITHIN:?} probe-0 is {state:?} ({status}) with no sample; its console:\n{}",
            console(tmp.path(), "probe-0")
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Whether `/api/stream` replays a `sample` of `probe-0` within one second.
fn sampled(address: SocketAddr, token: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect(address) else {
        return false;
    };
    if write!(
        stream,
        "GET /api/stream?t={token} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
        address.port()
    )
    .is_err()
    {
        return false;
    }
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut lines = BufReader::new(stream);
    let mut event = String::new();
    let mut line = String::new();
    while Instant::now() < deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero()
            || lines
                .get_ref()
                .set_read_timeout(Some(left))
                .is_err()
        {
            return false;
        }
        line.clear();
        match lines.read_line(&mut line) {
            Ok(0) | Err(_) => return false,
            Ok(_) => {}
        }
        let line = line.trim_end();
        if let Some(name) = line.strip_prefix("event: ") {
            name.clone_into(&mut event);
        } else if let Some(data) = line.strip_prefix("data: ")
            && event == "sample"
            && serde_json::from_str::<Value>(data)
                .is_ok_and(|sample| sample["instance_id"] == "probe-0")
        {
            return true;
        }
    }
    false
}
