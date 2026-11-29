//! A stand-in instance for the process launcher's tests.
//!
//! It prints its process id (`pid <id>`), its arguments and every `SPINDLE_*` and
//! `CLOUDSPEC_ESS_*` variable it was given, one per line, then writes `ready` to standard error.
//! With the setting `mode` = `exit` it exits with the code in the
//! setting `exit_code`. With `mode` = `telemetry` it counts one command and starts the telemetry
//! sender its launcher asked for. With `mode` = `listeners` it first prints `open <n>` for every
//! descriptor above 4 it was started with, then accepts on the descriptors in `SPINDLE_LISTEN_FD`
//! and `SPINDLE_INGRESS_FD`, answering each connection `fd <n>` with the descriptor that took
//! it. Otherwise, and after that, it runs until it is signalled.

use std::io::Write;
use std::net::TcpListener;
use std::os::fd::{BorrowedFd, FromRawFd, RawFd};
use std::time::Duration;

fn main() {
    let listeners = std::env::var("SPINDLE_SETTING_MODE").as_deref() == Ok("listeners");
    let started_with = if listeners { open_above(4) } else { Vec::new() };
    let mut out = std::io::stdout().lock();
    writeln!(out, "pid {}", std::process::id()).expect("stdout");
    for argument in std::env::args().skip(1) {
        writeln!(out, "arg {argument}").expect("stdout");
    }
    let mut variables: Vec<(String, String)> = std::env::vars()
        .filter(|(name, _)| name.starts_with("SPINDLE_") || name.starts_with("CLOUDSPEC_ESS_"))
        .collect();
    variables.sort();
    for (name, value) in &variables {
        writeln!(out, "env {name}={value}").expect("stdout");
    }
    for descriptor in &started_with {
        writeln!(out, "open {descriptor}").expect("stdout");
    }
    out.flush().expect("stdout");
    drop(out);
    eprintln!("ready");

    let setting = |name: &str| std::env::var(format!("SPINDLE_SETTING_{name}")).ok();
    if setting("MODE").as_deref() == Some("exit") {
        let code = setting("EXIT_CODE")
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        std::process::exit(code);
    }
    let _sender = (setting("MODE").as_deref() == Some("telemetry")).then(telemetry);
    if listeners {
        for variable in ["SPINDLE_LISTEN_FD", "SPINDLE_INGRESS_FD"] {
            if let Some(descriptor) = std::env::var(variable)
                .ok()
                .and_then(|value| value.parse::<RawFd>().ok())
            {
                std::thread::spawn(move || answer(descriptor));
            }
        }
    }
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

/// Every descriptor above `floor` this process holds, read from `/dev/fd` and checked once the
/// directory read is closed, so the directory's own descriptor is not among them.
fn open_above(floor: RawFd) -> Vec<RawFd> {
    let listed = std::fs::read_dir("/dev/fd")
        .expect("/dev/fd")
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<RawFd>().ok())
        .filter(|descriptor| *descriptor > floor)
        .collect::<Vec<_>>();
    listed
        .into_iter()
        // SAFETY: the descriptor is only borrowed for one `fcntl`, which fails on a closed one.
        .filter(|descriptor| {
            rustix::io::fcntl_getfd(unsafe { BorrowedFd::borrow_raw(*descriptor) }).is_ok()
        })
        .collect()
}

/// Answers each connection to the listener on `descriptor` with `fd <descriptor>`.
fn answer(descriptor: RawFd) {
    // SAFETY: the launcher handed this process the listener on `descriptor`, named by its
    // variable, and nothing else in the process takes it.
    let listener = unsafe { TcpListener::from_raw_fd(descriptor) };
    for mut stream in listener.incoming().flatten() {
        let _ = writeln!(stream, "fd {descriptor}");
    }
}

fn telemetry() -> spindle_telemetry::Sender {
    use spindle_telemetry::{Catalogue, Counter, Counters, Key, Kind, Outcome, Record, Source};

    let command = "fixture.Ping";
    let counters = std::sync::Arc::new(Counters::new(Catalogue {
        component: "fixture".to_owned(),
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
    match spindle_telemetry::Sender::from_env(counters) {
        Ok(Some(sender)) => sender,
        Ok(None) => panic!("mode telemetry, but no SPINDLE_TELEMETRY"),
        Err(error) => panic!("{error}"),
    }
}
