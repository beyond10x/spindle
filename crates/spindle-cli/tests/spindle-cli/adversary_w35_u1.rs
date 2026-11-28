//! Adversary cases for `story:link-bound-setting`: the bound within which `play --component`
//! reaches its peers and takes their links, as a flag and as the setting `link_within`.
//!
//! On Linux each case listens on a loopback host of its own (`127.54.35.<n>`); elsewhere on
//! `127.0.0.1`. Every process is killed with its group and reaped on drop, and every wait is
//! bounded well below the runner's 60 s.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use clap::CommandFactory as _;
use rustix::process::{Pid, Signal, kill_process_group};
use spindle_cli::cli::Cli;
use spindle_target::{
    Artifact, ENV_COMPONENT, ENV_LISTEN, ENV_PEER_PREFIX, LaunchPlan, Peer, Resources, env_name,
    launch_variables,
};

const TABLE: &str = "rally-table";
const WEST: &str = "rally-player-west";
const POLL: Duration = Duration::from_millis(20);

/// Every process case of this file: on Linux the `n`-th listens on `127.54.35.<n>`.
const CASES: [&str; 4] = [
    "the_setting_alone_sets_the_bound",
    "the_flag_wins_over_the_setting",
    "a_peer_that_listens_and_never_links_ends_the_process_within_the_bound",
    "one_bound_covers_reaching_the_peer_and_its_link",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace")
}

fn host_of(case: &str) -> Ipv4Addr {
    let place = CASES
        .iter()
        .position(|listed| *listed == case)
        .unwrap_or_else(|| panic!("{case} is not in CASES"));
    if cfg!(target_os = "linux") {
        Ipv4Addr::new(127, 54, 35, u8::try_from(place + 1).expect("few cases"))
    } else {
        Ipv4Addr::LOCALHOST
    }
}

/// An address on `host` that nothing listens on once this returns.
fn free(host: Ipv4Addr) -> SocketAddr {
    TcpListener::bind(SocketAddr::new(IpAddr::V4(host), 0))
        .expect("a loopback port")
        .local_addr()
        .expect("bound")
}

struct Proc {
    child: Child,
    console: PathBuf,
    status: Option<ExitStatus>,
}

impl Proc {
    /// `play --component rally-player-west`, its one peer the table at `table`, with `extra`
    /// arguments and `settings` as `SPINDLE_SETTING_<NAME>` variables.
    fn west(
        dir: &Path,
        listen: SocketAddr,
        table: SocketAddr,
        extra: &[&str],
        settings: &[(&str, &str)],
    ) -> Self {
        let tmp = dir.join("west.tmp");
        std::fs::create_dir_all(&tmp).expect("the process's TMPDIR");
        let console = dir.join("west.log");
        let out = std::fs::File::create(&console).expect("the console");
        let err = out.try_clone().expect("the console, twice");
        let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
        command
            .arg("play")
            .arg(root().join("examples/rally/ess"))
            .arg("--environment")
            .arg(root().join("examples/environments/laptop-processes.toml"))
            .args(["--target-score", "1", "--speed", "50"])
            .args(extra)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .process_group(0);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("SPINDLE_") {
                command.env_remove(name);
            }
        }
        command
            .env(ENV_COMPONENT, WEST)
            .env(ENV_LISTEN, listen.to_string())
            .env(
                format!("{ENV_PEER_PREFIX}{}", env_name(TABLE)),
                table.to_string(),
            )
            .env("TMPDIR", &tmp);
        for (name, value) in settings {
            command.env(format!("SPINDLE_SETTING_{}", env_name(name)), value);
        }
        Self {
            child: command.spawn().expect("b10x-spindle starts"),
            console,
            status: None,
        }
    }

    fn wait(&mut self, within: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + within;
        loop {
            if let Some(status) = self.status {
                return Some(status);
            }
            if let Some(status) = self.child.try_wait().expect("observable") {
                self.status = Some(status);
                return Some(status);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(POLL);
        }
    }

    fn console(&self) -> String {
        std::fs::read_to_string(&self.console).unwrap_or_default()
    }

    /// Waits at most `within` for the `{"component", "listening", …}` line; the instant seen.
    fn listening(&mut self, within: Duration) -> Instant {
        let deadline = Instant::now() + within;
        while !self.console().contains("\"listening\"") {
            assert!(
                Instant::now() < deadline,
                "never listening: {}",
                self.console()
            );
            assert!(
                self.wait(Duration::ZERO).is_none(),
                "ended: {}",
                self.console()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        Instant::now()
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        if self.status.is_none() {
            let _ = kill_process_group(Pid::from_child(&self.child), Signal::KILL);
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// `play --help` says the process exits 1 naming the peer it did not reach or link within the
/// bound; asserts exactly that, and that the console names `within 1s`.
fn exits_1_naming(west: &mut Proc, needle: &str) {
    let status = west.wait(Duration::from_secs(10));
    let console = west.console();
    assert_eq!(
        status.and_then(|status| status.code()),
        Some(1),
        "{status:?}: {console}"
    );
    assert!(console.contains(needle), "{console}");
    assert!(console.contains("within 1s"), "{console}");
}

/// D1 A: "a placement's `settings` can set it". The launcher hands a setting to the process as
/// `SPINDLE_SETTING_<NAME>`; with only that variable and no flag, the bound is 1 s.
#[test]
fn the_setting_alone_sets_the_bound() {
    let host = host_of("the_setting_alone_sets_the_bound");
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut west = Proc::west(
        dir.path(),
        free(host),
        free(host),
        &[],
        &[("link_within", "1")],
    );
    exits_1_naming(&mut west, TABLE);
}

/// The flag is given, so the setting is not read.
#[test]
fn the_flag_wins_over_the_setting() {
    let host = host_of("the_flag_wins_over_the_setting");
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut west = Proc::west(
        dir.path(),
        free(host),
        free(host),
        &["--link-within", "1"],
        &[("link_within", "600")],
    );
    exits_1_naming(&mut west, TABLE);
}

/// The second phase of the one bound: the table listens (a bare socket that never says
/// `hello`), so west reaches it, and west waits for a link from it that never comes. With
/// `--link-within 1` it exits 1 naming the table within the bound, not after 30 s.
#[test]
fn a_peer_that_listens_and_never_links_ends_the_process_within_the_bound() {
    let host = host_of("a_peer_that_listens_and_never_links_ends_the_process_within_the_bound");
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let table = TcpListener::bind(SocketAddr::new(IpAddr::V4(host), 0)).expect("the table");
    let mut west = Proc::west(
        dir.path(),
        free(host),
        table.local_addr().expect("bound"),
        &["--link-within", "1"],
        &[],
    );
    exits_1_naming(&mut west, &format!("has no link from {TABLE}"));
    drop(table);
}

/// D4 A: "one bound covers both, reaching the peers and their links". With a bound of 3 s the
/// table starts listening 2.5 s after west does and never links: west ends 3 s after it
/// listened, not 3 s after it reached the table (5.5 s).
#[test]
fn one_bound_covers_reaching_the_peer_and_its_link() {
    let host = host_of("one_bound_covers_reaching_the_peer_and_its_link");
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let table = free(host);
    let mut west = Proc::west(dir.path(), free(host), table, &["--link-within", "3"], &[]);
    let listened = west.listening(Duration::from_secs(20));
    std::thread::sleep(Duration::from_millis(2500));
    let _table = TcpListener::bind(table).expect("the table, late");
    let status = west.wait(Duration::from_secs(10));
    let ended = listened.elapsed();
    let console = west.console();
    assert_eq!(
        status.and_then(|status| status.code()),
        Some(1),
        "{status:?}: {console}"
    );
    assert!(console.contains("within 3s"), "{console}");
    assert!(
        ended < Duration::from_millis(4500),
        "ended {ended:?} after listening, over the one bound of 3 s: {console}"
    );
}

/// The launcher's name for the setting `link_within` is the variable `play` reads it from.
#[test]
fn the_launcher_hands_link_within_to_the_variable_play_reads() {
    let plan = LaunchPlan {
        instance_id: "west-1".to_owned(),
        component: WEST.to_owned(),
        settings: vec![("link_within".to_owned(), "7".to_owned())],
        artifact: Artifact::HostBinary {
            path: PathBuf::from("b10x-spindle"),
            args: Vec::new(),
        },
        request: Resources::default(),
        listen: SocketAddr::from(([127, 0, 0, 1], 7101)),
        peers: vec![Peer {
            component: TABLE.to_owned(),
            address: SocketAddr::from(([127, 0, 0, 1], 7100)),
        }],
    };
    let variables = launch_variables(&plan, None).expect("the variables");
    let command = Cli::command();
    let play = command.find_subcommand("play").expect("play");
    let read = play
        .get_arguments()
        .find(|argument| argument.get_id() == "link_within")
        .and_then(|argument| argument.get_env())
        .and_then(|name| name.to_str())
        .expect("play reads link_within from a variable")
        .to_owned();
    assert_eq!(
        variables.get(&read).map(String::as_str),
        Some("7"),
        "{read} in {variables:?}"
    );
}

/// The acceptance's `play --help`: it names the flag, its setting, its default, and that one
/// bound covers both phases.
#[test]
fn play_help_names_the_flag_its_setting_and_the_one_bound() {
    let output = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .args(["play", "--help"])
        .env_remove("SPINDLE_SETTING_LINK_WITHIN")
        .output()
        .expect("b10x-spindle runs");
    let help = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{help}");
    for needle in [
        "--link-within <SECONDS>",
        "SPINDLE_SETTING_LINK_WITHIN",
        "[default: 30]",
        "One bound",
    ] {
        assert!(help.contains(needle), "{needle} not in:\n{help}");
    }
    assert!(!help.contains("up to 30 s more"), "{help}");
}
