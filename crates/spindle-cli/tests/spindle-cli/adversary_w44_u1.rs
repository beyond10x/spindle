//! Adversary cases for `story:control-binds-instance-listeners` (wave 44, unit U1): `play
//! --component` given a `SPINDLE_LISTEN_FD` that names no listener it was handed.
//!
//! Each case starts the rally table as the process launcher would, from `launch_variables`,
//! through `/bin/sh`, which puts what the case names on the descriptor before it execs
//! `b10x-spindle`. Each waits at most [`ENDS_WITHIN`] for the refusal.

use std::io::Read;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use spindle_target::{Artifact, LaunchPlan, Peer, Resources, launch_variables};

/// How long a refused `play --component` may take to exit.
const ENDS_WITHIN: Duration = Duration::from_secs(30);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A loopback address nothing listens on now.
fn unused() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a loopback port")
}

/// The variables the process launcher gives the rally table with both players as its peers.
fn table_variables() -> Vec<(String, String)> {
    let plan = LaunchPlan {
        instance_id: "rally-table-0".to_owned(),
        component: "rally-table".to_owned(),
        settings: Vec::new(),
        artifact: Artifact::HostBinary {
            path: PathBuf::from(env!("CARGO_BIN_EXE_b10x-spindle")),
            args: Vec::new(),
        },
        request: Resources::default(),
        listen: unused(),
        peers: ["rally-player-west", "rally-player-east"]
            .into_iter()
            .map(|component| Peer {
                component: component.to_owned(),
                address: unused(),
            })
            .collect(),
    };
    launch_variables(&plan, None)
        .expect("the variables")
        .into_iter()
        .collect()
}

/// Runs the table with `SPINDLE_LISTEN_FD=<listen_fd>`, the shell redirection `redirect` applied
/// before the exec; its exit code and its standard error.
fn play(listen_fd: &str, redirect: &str) -> (Option<i32>, String) {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(format!("exec \"$0\" \"$@\" {redirect}"))
        .arg(env!("CARGO_BIN_EXE_b10x-spindle"))
        .arg("play")
        .arg(root().join("examples/rally/ess"))
        .arg("--environment")
        .arg(root().join("examples/environments/laptop-processes.toml"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("SPINDLE_") {
            command.env_remove(name);
        }
    }
    command
        .envs(table_variables())
        .env("SPINDLE_LISTEN_FD", listen_fd);
    let mut child = command.spawn().expect("the table starts");
    let deadline = Instant::now() + ENDS_WITHIN;
    let status = loop {
        if let Some(status) = child.try_wait().expect("the table is observable") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "play --component with SPINDLE_LISTEN_FD={listen_fd} did not end within {ENDS_WITHIN:?}"
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut stderr = String::new();
    let _ = child
        .stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut stderr);
    (status.code(), stderr)
}

/// D5: `SPINDLE_LISTEN_FD` naming a descriptor that holds a file, one that is closed, and a value
/// that is no descriptor each make `play --component` exit 1, naming the variable and why.
#[test]
fn play_component_refuses_a_listen_fd_that_is_no_listener() {
    for (listen_fd, redirect, why) in [
        ("3", "3</dev/null", "not a listening stream socket"),
        ("900", "", "not open"),
        ("three", "", "not a descriptor above 2"),
    ] {
        let (code, stderr) = play(listen_fd, redirect);
        assert_eq!(code, Some(1), "SPINDLE_LISTEN_FD={listen_fd}:\n{stderr}");
        for named in [format!("SPINDLE_LISTEN_FD={listen_fd}"), why.to_owned()] {
            assert!(
                stderr.contains(&named),
                "SPINDLE_LISTEN_FD={listen_fd}: {named:?} is not in:\n{stderr}"
            );
        }
    }
}
