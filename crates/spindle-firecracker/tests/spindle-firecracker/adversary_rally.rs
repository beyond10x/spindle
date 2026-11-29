//! Adversary cases for the rally VM tests on Firecracker (`rally.rs`): what `task check:vm`
//! shows when a case does not run.
//!
//! Each case runs this crate's test binary on a `rally::` case the way `task check:vm` does
//! (`--include-ignored`, output captured by the test harness) and reads what it prints and how it
//! exits. None of them boots a VM: every run lacks a prerequisite or a guest binary.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIRECRACKER_MATCH: &str =
    "rally::a_match_between_three_firecracker_microvms_ends_with_a_winner";

/// This crate's test binary, which carries the rally cases as `rally::*`.
fn rally_binary() -> PathBuf {
    std::env::current_exe().expect("this test binary")
}

fn run(binary: &Path, test: &str, configure: impl FnOnce(&mut Command)) -> Output {
    let mut command = Command::new(binary);
    command.args(["--include-ignored", "--exact", test]);
    configure(&mut command);
    command.output().expect("the rally test binary runs")
}

fn text(output: &Output) -> String {
    format!(
        "status: {}\n--- stdout\n{}\n--- stderr\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Acceptance: each VM test is "skipped with its reason where a prerequisite is absent". Run as
/// `task check:vm` runs it, a case without `SPINDLE_FIRECRACKER_KERNEL` must say so; the harness
/// swallows what a passing case printed, so the run reads `ok` and names no reason.
#[test]
fn a_skipped_firecracker_rally_case_names_its_reason_in_the_gate_output() {
    let binary = rally_binary();
    let output = run(&binary, FIRECRACKER_MATCH, |command| {
        command.env_remove("SPINDLE_FIRECRACKER_KERNEL");
    });
    let shown = text(&output);
    assert!(
        shown.contains("SPINDLE_FIRECRACKER_KERNEL"),
        "the gate shows no reason why {FIRECRACKER_MATCH} did not run:\n{shown}"
    );
}

/// Acceptance names four prerequisites a VM test may skip on: `/dev/kvm`, QEMU, the Firecracker
/// binary or its kernel. The guest binaries are not one of them: `task check:vm` builds them
/// before the tests, so on a checkout with every prerequisite and no guest binary the case must
/// fail naming the missing binary and `task check:vm`, and must not build it (`$CARGO`).
#[test]
#[ignore = "needs /dev/kvm: run by task check:vm"]
fn missing_guest_binaries_do_not_pass_the_firecracker_rally_case() {
    if std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/kvm")
        .is_err()
    {
        panic!("/dev/kvm is a prerequisite of this case's premise: run it on a KVM host");
    }
    let binary = rally_binary();
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let empty = scratch.path().join("no-binaries");
    std::fs::create_dir(&empty).expect("an empty directory");
    let marker = scratch.path().join("cargo-ran");
    let stub = scratch.path().join("cargo");
    std::fs::write(
        &stub,
        format!("#!/bin/sh\n: > '{}'\nexit 1\n", marker.display()),
    )
    .expect("the cargo stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
        .expect("the cargo stub is executable");
    let present = std::env::current_exe().expect("a file that exists");
    let output = run(&binary, FIRECRACKER_MATCH, |command| {
        command
            .env("SPINDLE_FIRECRACKER", &present)
            .env("SPINDLE_FIRECRACKER_KERNEL", &present)
            .env("SPINDLE_GUEST_BIN_DIR", &empty)
            .env("CARGO", &stub);
    });
    let shown = text(&output);
    assert!(
        !output.status.success(),
        "{FIRECRACKER_MATCH} passed with every prerequisite present and no guest binary, \
         without booting a VM:\n{shown}"
    );
    assert!(
        !marker.exists(),
        "{FIRECRACKER_MATCH} ran `$CARGO` to build the guest binaries:\n{shown}"
    );
    let missing = empty.join("spindle-guest-init");
    assert!(
        shown.contains(&missing.display().to_string()),
        "the output does not name {}:\n{shown}",
        missing.display()
    );
    assert!(
        shown.contains("task check:vm"),
        "the output does not name `task check:vm`:\n{shown}"
    );
}
