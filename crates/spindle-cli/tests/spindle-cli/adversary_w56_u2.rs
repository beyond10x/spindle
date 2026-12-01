//! Adversary cases of wave 56 unit U2 (`story:postgres-lane-lease-case-headroom`): the setting
//! `database_transaction_timeout` as `run` reads it, at its edges. The unit's own case drives
//! only values the reader refuses, and the lane case only 3, so a reader that also refused 1 or
//! 10 stayed green. Every case here reaches no database: the URL names a loopback port nothing
//! listens on, so a value the reader admits ends at the connection, and one it refuses ends
//! before it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SETTINGS: [&str; 7] = [
    "SPINDLE_SETTING_DATABASE_URL",
    "SPINDLE_SETTING_DATABASE_CA",
    "SPINDLE_SETTING_DATABASE_SCHEMA",
    "SPINDLE_SETTING_DATABASE_POOL",
    "SPINDLE_SETTING_DATABASE_CONNECTIONS",
    "SPINDLE_SETTING_DATABASE_LEASE",
    "SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT",
];
const VARIABLE: &str = "SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT";
const NOWHERE: &str = "postgres://serving:n0t-printed-w56@127.0.0.1:1/rally";
/// How long a `run` that refuses before listening may take to exit.
const EXIT: Duration = Duration::from_secs(20);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `run` of rally on the PostgreSQL environment, every database setting cleared, then the URL
/// and the transaction timeout set to `timeout`: its exit code and stderr. It must exit by
/// itself: nothing listens at the URL.
fn run_with(timeout: &str) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command.current_dir(root()).args([
        "run",
        "examples/rally/ess",
        "--environment",
        "examples/environments/postgres.toml",
    ]);
    for variable in SETTINGS {
        command.env_remove(variable);
    }
    command
        .env("SPINDLE_SETTING_DATABASE_URL", NOWHERE)
        .env(VARIABLE, timeout)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("b10x-spindle starts");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + EXIT;
    let status = loop {
        if let Some(status) = child.try_wait().expect("the run is waited on") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{timeout:?}: run neither exited nor refused within {EXIT:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    (status.code(), reader.join().expect("stderr is read"))
}

/// `1` and `10`, the two edges of "whole seconds from 1 to 10", a value between them and an empty
/// value (read as not given, as every `database_*` setting is) pass the reader: `run` goes on to
/// connect and exits 1 naming the unreachable server, not the setting.
#[test]
fn adversary_w56_u2_one_ten_and_empty_pass_the_setting_and_reach_the_connection() {
    for timeout in ["1", "10", "7", ""] {
        let (code, stderr) = run_with(timeout);
        assert_eq!(code, Some(1), "{timeout:?}: {stderr}");
        assert!(
            !stderr.contains("database_transaction_timeout"),
            "{timeout:?} is a whole number of seconds from 1 to 10, or not given, and is refused: \
             {stderr}"
        );
        assert!(
            stderr.contains("no connection"),
            "{timeout:?} passes the setting and fails at the connection: {stderr}"
        );
    }
}

/// Whitespace around a number, a decimal or exponent form of 10, hexadecimal, a number past
/// `u64` and the largest `u64` are each refused before anything connects, naming the setting,
/// its variable and the value.
#[test]
fn adversary_w56_u2_more_malformed_values_are_refused_before_connecting() {
    for timeout in [
        " 3",
        "3 ",
        "10.0",
        "1e1",
        "0x3",
        "18446744073709551615",
        "18446744073709551616",
        "-0",
    ] {
        let (code, stderr) = run_with(timeout);
        assert_eq!(code, Some(1), "{timeout:?}: {stderr}");
        for named in ["database_transaction_timeout", VARIABLE, timeout.trim()] {
            assert!(
                stderr.contains(named),
                "{timeout:?}: the refusal names {named}: {stderr}"
            );
        }
        assert!(
            !stderr.contains("no connection"),
            "{timeout:?} is refused before anything connects: {stderr}"
        );
        assert!(
            !stderr.contains("n0t-printed-w56"),
            "the refusal prints the password: {stderr}"
        );
    }
}
