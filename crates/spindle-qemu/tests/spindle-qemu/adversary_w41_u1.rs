//! Adversary, wave 41 U1 (`story:vm-tests-under-the-runner-budget`).
//!
//! `guest_binaries::check_vm_runs_the_vm_tests_under_nextest_on_the_default_profile` checks that
//! the test step of `task check:vm` is `cargo nextest run` with `-p spindle-qemu`,
//! `-p spindle-firecracker` and `--run-ignored all`, and without `--profile`. It stays green when
//! the step loses its 120 s bound (`scripts/within.sh 120`) or gains `--fail-fast`, which stops the
//! run at the first failure: on a host without Firecracker that is a Firecracker case, and the
//! QEMU results are lost, the defect the story was written for. The case here runs `task check:vm`
//! with a `cargo` stub and an `sh` stub that fetches no Firecracker, as that case does, and checks
//! the step's whole command line, as the story decided it, and the bound it runs under. It boots no
//! VM, needs no KVM and makes no network call.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The test step's arguments to `cargo`, as `story:vm-tests-under-the-runner-budget` decided them.
const PLANNED: [&str; 9] = [
    "nextest",
    "run",
    "--locked",
    "-p",
    "spindle-qemu",
    "-p",
    "spindle-firecracker",
    "--run-ignored",
    "all",
];

/// The directory holding `program` on `PATH`, if any.
fn on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find(|dir| dir.join(program).is_file())
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root")
}

/// The test step of `task check:vm` (`cargo nextest run`, not its `--no-run` build), run from the
/// Taskfile in `root` with `cargo` a stub that builds and runs nothing: its arguments, and the
/// command line of the process that started it.
struct TestStep {
    argv: Vec<String>,
    parent: Vec<String>,
}

fn test_step(task: &Path, root: &Path) -> TestStep {
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let bin = scratch.path().join("bin");
    std::fs::create_dir(&bin).expect("the stub directory");
    let argv = scratch.path().join("argv");
    let parent = scratch.path().join("parent");
    let stub = bin.join("cargo");
    std::fs::write(
        &stub,
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = nextest ] && [ \"$2\" = run ]; then\n\
             \x20   case \" $* \" in *' --no-run '*) exit 0 ;; esac\n\
             \x20   printf '%s\\n' \"$@\" > '{}'\n\
             \x20   tr '\\000' '\\n' < /proc/$PPID/cmdline > '{}'\n\
             fi\n\
             exit 0\n",
            argv.display(),
            parent.display()
        ),
    )
    .expect("the cargo stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
        .expect("the cargo stub is executable");
    // `vm:firecracker` fetches over the network; `sh` skips its script and runs every other one.
    let sh = bin.join("sh");
    std::fs::write(
        &sh,
        "#!/bin/sh\n\
         [ \"$1\" = scripts/firecracker-fetch.sh ] && exit 0\n\
         exec /bin/sh \"$@\"\n",
    )
    .expect("the sh stub");
    std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755))
        .expect("the sh stub is executable");
    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .expect("a PATH");
    let output = Command::new(task.join("task"))
        .current_dir(root)
        .arg("--taskfile")
        .arg(root.join("Taskfile.yml"))
        .arg("check:vm")
        .env("PATH", path)
        .env_remove("SPINDLE_GUEST_BIN_DIR")
        .output()
        .expect("task runs");
    let shown = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success(),
        "task check:vm with a cargo stub failed ({}):\n{shown}",
        output.status
    );
    let read = |path: &Path| -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap_or_else(|_| panic!("task check:vm ran no `cargo nextest run` step:\n{shown}"))
            .lines()
            .map(str::to_owned)
            .collect()
    };
    TestStep {
        argv: read(&argv),
        parent: read(&parent),
    }
}

/// What `story:vm-tests-under-the-runner-budget` decided for the test step of the Taskfile in
/// `root`: the planned arguments and nothing else (no `--fail-fast`, `--max-fail`, profile or
/// filter), started by `scripts/within.sh 120`.
fn assert_the_planned_step(task: &Path, root: &Path) {
    let step = test_step(task, root);
    assert_eq!(
        step.argv,
        PLANNED,
        "the test step of task check:vm is not the planned `cargo {}`",
        PLANNED.join(" ")
    );
    assert!(
        step.parent
            .windows(2)
            .any(|pair| pair[0].ends_with("scripts/within.sh") && pair[1] == "120"),
        "the test step of task check:vm does not run under `scripts/within.sh 120`; its parent \
         is `{}`",
        step.parent.join(" ")
    );
}

#[test]
fn check_vm_runs_the_planned_test_step_under_its_120_s_bound() {
    let Some(task) = on_path("task") else {
        eprintln!("skipped: no `task` on PATH");
        return;
    };
    assert_the_planned_step(&task, &workspace_root());
}
