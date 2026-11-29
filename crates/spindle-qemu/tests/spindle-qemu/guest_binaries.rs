//! The guest binaries of the VM tests are built once by `task check:vm`, before the tests, and
//! found through `SPINDLE_GUEST_BIN_DIR`. A VM test never builds them itself.
//!
//! The cases here run this crate's test binary on VM cases with the ignored ones included
//! (`--include-ignored`, output captured by the test harness, as `cargo nextest run --run-ignored
//! all` in `task check:vm` runs each case), with no guest binaries and a `cargo` stub that leaves a
//! marker when it runs; others run `task check:vm` with a `cargo` stub and read its test step. They
//! boot no VM and need no KVM.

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

/// The directory holding `program` on `PATH`, if any.
fn on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find(|dir| dir.join(program).is_file())
}

fn workspace_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root")
}

/// What the test step of `task check:vm` (`cargo nextest run`, not its `--no-run` build) sees,
/// with `cargo` a stub that builds and runs nothing, and `caller` the caller's own
/// `SPINDLE_GUEST_BIN_DIR`, if any: its `SPINDLE_GUEST_BIN_DIR` and its arguments.
fn check_vm_tests_read(
    task_dir: &std::path::Path,
    caller: Option<&std::path::Path>,
) -> (String, Vec<String>) {
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let bin = scratch.path().join("bin");
    std::fs::create_dir(&bin).expect("the stub directory");
    let seen = scratch.path().join("seen");
    let argv = scratch.path().join("argv");
    let stub = bin.join("cargo");
    std::fs::write(
        &stub,
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = nextest ] && [ \"$2\" = run ]; then\n\
             \x20   case \" $* \" in *' --no-run '*) exit 0 ;; esac\n\
             \x20   printf '%s' \"${{SPINDLE_GUEST_BIN_DIR-unset}}\" > '{}'\n\
             \x20   printf '%s\\n' \"$@\" > '{}'\n\
             fi\n\
             exit 0\n",
            seen.display(),
            argv.display()
        ),
    )
    .expect("the cargo stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
        .expect("the cargo stub is executable");
    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .expect("a PATH");
    let root = workspace_root();
    let mut command = Command::new(task_dir.join("task"));
    command
        .current_dir(&root)
        .arg("--taskfile")
        .arg(root.join("Taskfile.yml"))
        .arg("check:vm")
        .env("PATH", path)
        .env_remove("SPINDLE_GUEST_BIN_DIR");
    if let Some(caller) = caller {
        command.env("SPINDLE_GUEST_BIN_DIR", caller);
    }
    let output = command.output().expect("task runs");
    assert!(
        output.status.success(),
        "task check:vm with a cargo stub failed ({}):\n{}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let seen = std::fs::read_to_string(&seen).unwrap_or_else(|_| {
        panic!(
            "task check:vm ran no `cargo nextest run` test step:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    let argv = std::fs::read_to_string(&argv).expect("the test step's arguments");
    (seen, argv.lines().map(str::to_owned).collect())
}

/// `story:vm-tests-under-the-runner-budget`: `task check:vm` runs the VM tests of both launchers
/// through `cargo nextest run` on the default profile, whose `slow-timeout` kills a test at 60 s
/// (`.config/nextest.toml`); `cargo test` kills none.
#[test]
fn check_vm_runs_the_vm_tests_under_nextest_on_the_default_profile() {
    let Some(task_dir) = on_path("task") else {
        eprintln!("skipped: no `task` on PATH");
        return;
    };
    let (_, argv) = check_vm_tests_read(&task_dir, None);
    let shown = argv.join(" ");
    assert_eq!(
        argv.get(..2),
        Some(&["nextest".to_owned(), "run".to_owned()][..]),
        "{shown}"
    );
    for pair in [
        ["-p", "spindle-qemu"],
        ["-p", "spindle-firecracker"],
        ["--run-ignored", "all"],
    ] {
        assert!(
            argv.windows(2).any(|window| window == pair),
            "the test step lacks `{}`: {shown}",
            pair.join(" ")
        );
    }
    assert!(
        argv.iter().all(|arg| !arg.starts_with("--profile")),
        "the test step names a profile other than the default: {shown}"
    );
}

/// Adversary, wave 40 U2: `task check:vm` builds the guest binaries into this workspace's
/// `target/x86_64-unknown-linux-musl/release` and, per AGENTS.md, "sets `SPINDLE_GUEST_BIN_DIR` to
/// where they are". Task's `env:` does not override a variable the caller already has, so a
/// caller with `SPINDLE_GUEST_BIN_DIR` set (what the Firecracker test docs told users to do
/// before this change) gets a fresh build in one place and VM tests that boot whatever is in
/// another, or skip (the four QEMU adversary cases) when nothing is there.
#[test]
fn check_vm_points_the_tests_at_the_binaries_it_built_whatever_the_caller_set() {
    let Some(task_dir) = on_path("task") else {
        eprintln!("skipped: no `task` on PATH");
        return;
    };
    let built = workspace_root()
        .join("target")
        .join(spindle_qemu::GUEST_TARGET)
        .join("release");
    assert_eq!(
        PathBuf::from(check_vm_tests_read(&task_dir, None).0),
        built,
        "without a caller's SPINDLE_GUEST_BIN_DIR"
    );
    let elsewhere = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    assert_eq!(
        PathBuf::from(check_vm_tests_read(&task_dir, Some(elsewhere.path())).0),
        built,
        "with the caller's SPINDLE_GUEST_BIN_DIR={}: the VM tests read a directory the build did \
         not write",
        elsewhere.path().display()
    );
}
