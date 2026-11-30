//! Adversary cases of wave 50 U1 (`story:run-reads-cloudspec-events-environment`): the
//! boundaries of the `CLOUDSPEC_ESS_*` event and state variables the unit's own cases leave out.
//!
//! - `--state ""` is refused by clap, so a served run never keeps its state in its working
//!   directory by an empty `--state`; `CLOUDSPEC_ESS_STATE_DIR` stands for `--state` (D1, D4), and
//!   an empty value must not put the lock and the SQLite files into the working directory either.
//! - D2: "exit 3 ... a name no component of the specification publishes". `*` beside a name must
//!   not let that name through unchecked.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::egress::{BINDING, SPEC, Served, root};

const STARTUP: Duration = Duration::from_secs(30);

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a temporary directory")
}

/// An environment keeping state in `store`, serving HTTP on loopback, written into `directory`.
fn environment(directory: &Path, store: &str) -> std::path::PathBuf {
    let text = format!(
        "format = \"spindle-environment/1\"\nname = \"events\"\nos = \"linux\"\narch = \"x86_64\"\n\n\
         [provides]\n\"store.durable\" = [\"{store}\"]\n\"store.ephemeral\" = [\"memory\"]\n\
         \"identity.mint\" = [\"uuid-v4\"]\nclock = [\"system\"]\ntimer = [\"tokio\"]\n\
         channel = [\"in-process\"]\nprojection = [\"in-process\"]\n\
         \"ingress.network\" = [\"http-loopback\"]\n\"external.*\" = [\"operator-prompt\"]\n"
    );
    let path = directory.join("events.toml");
    std::fs::write(&path, text).expect("the environment is written");
    path
}

/// A served `run` of the fixture, absolute paths, in `working`, with only `variables` of the
/// `CLOUDSPEC_ESS_*` family set.
fn serving(environment: &Path, working: &Path, variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command
        .current_dir(working)
        .arg("run")
        .arg(root().join(SPEC))
        .arg("--http")
        .arg(root().join(BINDING))
        .arg("--environment")
        .arg(environment);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CLOUDSPEC_ESS_") {
            command.env_remove(name);
        }
    }
    command.envs(variables.iter().copied());
    command
}

/// `command` started: `Ok` once it listens, `Err` with its exit code and stderr where it stops.
fn start(mut command: Command) -> Result<Served, (Option<i32>, String)> {
    let mut child = command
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
        let _ = sender.send(line);
        let _ = std::io::copy(&mut reader, &mut std::io::sink());
    });
    let line = receiver.recv_timeout(STARTUP).unwrap_or_default();
    let address = serde_json::from_str::<serde_json::Value>(&line)
        .ok()
        .and_then(|ready| ready["listening"].as_str().map(str::to_owned))
        .and_then(|address| address.parse().ok());
    if let Some(address) = address {
        return Ok(Served { child, address });
    }
    let deadline = Instant::now() + STARTUP;
    let status = loop {
        if let Some(status) = child.try_wait().expect("the run is waited on") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            break child.wait().expect("the run is reaped");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Err((
        status.code(),
        stderr_read.recv_timeout(STARTUP).unwrap_or_default(),
    ))
}

/// The names of the entries of `directory`, sorted.
fn entries(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .expect("the directory is read")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// An empty `CLOUDSPEC_ESS_STATE_DIR` stands for no directory: refused as `--state ""` is, or
/// ignored. Either way the run keeps no lock and no SQLite file in its working directory, which in
/// a pod is the image's working directory and not the volume claim.
#[test]
fn an_empty_state_directory_keeps_no_state_in_the_working_directory() {
    let documents = scratch();
    let working = scratch();
    let environment = environment(documents.path(), "sqlite");
    match start(serving(
        &environment,
        working.path(),
        &[("CLOUDSPEC_ESS_STATE_DIR", "")],
    )) {
        Ok(served) => {
            served.open("t1");
            served.terminate();
        }
        Err((code, stderr)) => {
            assert_eq!(code, Some(2), "refused as --state \"\" is: {stderr}");
        }
    }
    assert_eq!(
        entries(working.path()),
        Vec::<String>::new(),
        "an empty CLOUDSPEC_ESS_STATE_DIR kept the run's state in its working directory"
    );
}

/// D2: an event no component publishes exits 3 before listening, the event named. `*` beside it
/// does not make the name valid: the list names it.
#[test]
fn a_star_beside_an_unpublished_event_exits_3() {
    let documents = scratch();
    let environment = environment(documents.path(), "sqlite");
    let result = start(serving(
        &environment,
        documents.path(),
        &[
            ("CLOUDSPEC_ESS_EVENTS_URL", "http://127.0.0.1:9/inbox"),
            ("CLOUDSPEC_ESS_EVENTS", "*,tasks.board.Nothing"),
        ],
    ));
    match result {
        Ok(served) => {
            drop(served);
            panic!("run listened with tasks.board.Nothing in CLOUDSPEC_ESS_EVENTS beside *");
        }
        Err((code, stderr)) => {
            assert_eq!(code, Some(3), "{stderr}");
            assert!(stderr.contains("tasks.board.Nothing"), "{stderr}");
        }
    }
}
