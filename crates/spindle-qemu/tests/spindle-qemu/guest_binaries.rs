//! The guest binaries of the VM tests are built once by `task check:vm`, before the tests, and
//! found through `SPINDLE_GUEST_BIN_DIR`. A VM test never builds them itself.
//!
//! The case here runs this crate's test binary on a VM case the way `task check:vm` does
//! (`--include-ignored`, output captured by the test harness), with no guest binaries and a `cargo`
//! stub that leaves a marker when it runs. It boots no VM and needs no KVM.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const BOOT_CASE: &str = "microvm::a_qemu_microvm_instance_boots_and_runs_b10x_spindle";

/// The adversary cases that are not ignored and boot a guest when the host can.
const ADVERSARY_CASES: [&str; 4] = [
    "adversary::a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report",
    "adversary::a_second_launch_of_a_running_instance_id_is_refused",
    "adversary::qemu_does_not_outlive_the_process_that_launched_it",
    "adversary::no_process_outside_the_launcher_receives_the_vm_network",
];

/// An empty guest binary directory, and a `cargo` stub that creates the marker when it runs.
struct Setup {
    _scratch: tempfile::TempDir,
    empty: PathBuf,
    marker: PathBuf,
    stub: PathBuf,
}

fn setup() -> Setup {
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
    Setup {
        _scratch: scratch,
        empty,
        marker,
        stub,
    }
}

/// Runs this crate's test binary on `cases` without guest binaries; its status and output.
fn run(setup: &Setup, cases: &[&str], extra: &[&str]) -> (bool, String) {
    let output = Command::new(std::env::current_exe().expect("this test binary"))
        .args(["--include-ignored", "--exact"])
        .args(extra)
        .args(cases)
        .env("SPINDLE_GUEST_BIN_DIR", &setup.empty)
        .env("CARGO", &setup.stub)
        .output()
        .expect("the test binary runs");
    let shown = format!(
        "status: {}\n--- stdout\n{}\n--- stderr\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), shown)
}

#[test]
fn the_adversary_vm_cases_skip_without_the_guest_binaries_and_do_not_build_them() {
    let setup = setup();
    let (passed, shown) = run(&setup, &ADVERSARY_CASES, &["--nocapture"]);
    assert!(passed, "the adversary VM cases did not skip:\n{shown}");
    assert!(
        !setup.marker.exists(),
        "an adversary VM case ran `$CARGO` to build the guest binaries:\n{shown}"
    );
    let missing = setup.empty.join("spindle-qemu-init");
    let reason = format!("skipped: {}", missing.display());
    assert_eq!(
        shown.matches(&reason).count(),
        ADVERSARY_CASES.len(),
        "each adversary VM case names `{reason}`:\n{shown}"
    );
}

#[test]
fn a_vm_test_without_the_guest_binaries_names_them() {
    let setup = setup();
    let (passed, shown) = run(&setup, &[BOOT_CASE], &[]);
    let Setup { empty, marker, .. } = &setup;

    assert!(
        !passed,
        "{BOOT_CASE} passed without guest binaries:\n{shown}"
    );
    assert!(
        !marker.exists(),
        "{BOOT_CASE} ran `$CARGO` to build the guest binaries:\n{shown}"
    );
    let missing = empty.join("spindle-qemu-init");
    assert!(
        shown.contains(&missing.display().to_string()),
        "the output does not name {}:\n{shown}",
        missing.display()
    );
    assert!(
        shown.contains("task check:vm"),
        "the output does not name `task check:vm`:\n{shown}"
    );
    assert!(
        !shown.contains("/dev/kvm"),
        "the guest binaries are looked up after the host's VM prerequisites:\n{shown}"
    );
}
