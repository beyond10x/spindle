---
format: aep.planning-md/3
id: story:vm-guest-binaries-built-by-check-vm
kind: story
status: implemented
title: task check:vm builds the guest binaries once
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/adversary_rally.rs
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/rally.rs
- confidence: cited
  path: crates/spindle-qemu/src/lib.rs
- confidence: cited
  path: crates/spindle-qemu/src/static_build.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary.rs
- confidence: inferred
  path: crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs
- confidence: inferred
  path: crates/spindle-qemu/tests/spindle-qemu/main.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/microvm.rs
- confidence: cited
  path: crates/spindle-qemu/tests/support/rally.rs
revision: 16
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T04:50:14Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T04:50:15Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T07:29:38Z", actor: "human:operator", revision: 16, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
## Outcome

`task check:vm` builds the static musl guest binaries of both launchers once, in one step before
the VM tests, and exports where they are in `SPINDLE_GUEST_BIN_DIR`. The VM tests of
`spindle-qemu` and `spindle-firecracker` read the binaries from there and run no nested
`cargo build`. The Firecracker binary and its kernel stay host inputs, read as today
(`SPINDLE_FIRECRACKER` or `PATH`, `SPINDLE_FIRECRACKER_KERNEL`).

## Origin

Found in wave 6 while running `task check:vm` for `story:rally-runs-in-three-microvms`. Today one
run of `check:vm` starts 6 nested `$CARGO build` calls, 2 of them cold:

- Firecracker: `guest_binaries()` in the rally test (`--release`), a debug build in
  `the_same_rally_placement_runs_on_qemu_and_on_firecracker`, and a release build in the
  `adversary_rally` subprocess.
- QEMU: `StaticBinaries::build` (debug) from `microvm.rs`, `adversary.rs` and `support/rally.rs`,
  once per call.

This is an expensive build inside the tests, which the test budget forbids. `check:vm` in
`Taskfile.yml:234-237` only runs `cargo test`.

## Acceptance

- `check:vm` runs one `cargo build --locked --release --target x86_64-unknown-linux-musl` of
  `b10x-spindle`, `spindle-guest-init`, `spindle-qemu-init` and `spindle-qemu-probe` before
  `cargo test`, and exports `SPINDLE_GUEST_BIN_DIR` to the tests.
- `prepare()` (`microvm.rs:42-66`, and the same in `adversary.rs:46` and `support/rally.rs:318`)
  looks up the guest binaries before it checks the host's VM prerequisites
  (`spindle_qemu::vm_prerequisites`). So a run without the binaries fails on them on every host,
  with or without KVM.
- `a_vm_test_without_the_guest_binaries_names_them`, in a new module
  `crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs` (its `mod` line in `main.rs`, Linux
  only), not ignored, needs no KVM. It runs this crate's test binary as a subprocess on
  `microvm::a_qemu_microvm_instance_boots_and_runs_b10x_spindle` with `--include-ignored --exact`,
  `SPINDLE_GUEST_BIN_DIR` set to an empty directory and `CARGO` set to a stub script that writes a
  marker file. The subprocess fails, its output names the missing path and `task check:vm` and
  does not name `/dev/kvm`, and the marker file does not exist. It runs under 60 s.
- The same holds for the Firecracker launcher:
  `missing_guest_binaries_do_not_pass_the_firecracker_rally_case` (`adversary_rally.rs:56`) stays
  ignored and run by `check:vm`, because it needs `/dev/kvm` as today. It also asserts that the
  output names the missing path and `task check:vm`, and that a `CARGO` stub's marker file does not
  exist.
- The 4 QEMU adversary tests that are not ignored (`adversary.rs:254`, `:325`, `:369`, `:443`)
  skip with a named reason when the binaries are missing. They do not build them.
- `git grep -n 'Command::new(&cargo)'` and `git grep -n 'StaticBinaries::build'` under
  `crates/spindle-qemu/tests` and `crates/spindle-firecracker/tests` find nothing.
- The report names the time of the old nested builds and of the new step, each cold and warm.

## Decided when scoped

The coordinator took each option on 2026-11-29; D5 and D6 were added after critic round 1.

- D1 A: one release build of all four binaries in `check:vm`. The QEMU guests switch from debug to
  release, like the Firecracker guests.
- D2 A: `StaticBinaries::build` becomes a lookup in `SPINDLE_GUEST_BIN_DIR` (default
  `target/x86_64-unknown-linux-musl/release`). It names the missing path and `task check:vm`.
- D3 A: the timing is taken outside the VM tests. Before: `time` of the two nested build commands
  as written, cold into a fresh `--target-dir` under `target/`, then one warm rerun. After: `time`
  of the new step, cold and warm.
- D4 A: `adversary.rs:269` compiles a `rustc` helper per test. It stays out of this story, and the
  report names it.
- D5 A: the first draft also had `check:vm` locate the Firecracker binary and its kernel and export
  where they are. That is dropped. Both are host inputs, read as today (`SPINDLE_FIRECRACKER` or
  `PATH`, `SPINDLE_FIRECRACKER_KERNEL`), and Firecracker is not installed on the build host, so a
  task step could only pass the same variables through.
- D6 A: the guest binaries are looked up before the VM prerequisites, so the new test proves "no
  cargo" and "names the binaries" on a host without KVM too. It lives in its own module, so it does
  not edit the tcp test's region of `microvm.rs` that U3 owns.

## Scope

Derived 2026-11-29 by `story-scoper` at 96bde3947. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** the `spindle-qemu` and `spindle-firecracker` integration tests, and
  `Taskfile.yml` `check:vm` (`:234-237`) — cited
- **Files:** `crates/spindle-firecracker/tests/spindle-firecracker/rally.rs` `guest_binaries()`
  (`:74`, a release musl build of `b10x-spindle` and `spindle-guest-init` into `target/`) — cited
- **Files:** `crates/spindle-qemu/src/static_build.rs` `StaticBinaries::build` (a debug musl build
  of `b10x-spindle`, `spindle-qemu-init` and `spindle-qemu-probe` into
  `target/tmp/spindle-qemu/musl-target`) — cited
- **Files:** its callers `crates/spindle-qemu/tests/support/rally.rs` `qemu()` (`:318`, included by
  both crates through `#[path]`), `crates/spindle-qemu/tests/spindle-qemu/microvm.rs` `prepare()`
  (`:42-66`, the build at `:46`), `crates/spindle-qemu/tests/spindle-qemu/adversary.rs` `prepare()`
  (`:46`) — cited
- **Files:** readers that already take `SPINDLE_GUEST_BIN_DIR`:
  `crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs` `requirements()` `:69` and
  `host()` `:93`, `crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs` `host()`
  `:202` — cited
- **Files:** `crates/spindle-firecracker/tests/spindle-firecracker/adversary_rally.rs:56`, whose
  premise "check:vm does not build them" changes — cited
- **Symbols:** `StaticBinaries::build`, `BuildError`, `guest_binaries`, `qemu()`, `requirements`,
  `a_vm_test_that_cannot_run_names_everything_it_misses` (`firecracker.rs:421`, asserts that the
  message holds `x86_64-unknown-linux-musl`) — cited
- **Files:** a new module `crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs` and its `mod` line in `crates/spindle-qemu/tests/spindle-qemu/main.rs`, where U3 also adds `mod probe;` — inferred (added after critic round 1)
- **Documents:** `AGENTS.md:124-129`, the VM tests paragraph — inferred
- **Would collide with:** U3 `story:qemu-tcp-test-intermittent` in `microvm.rs`: this story edits
  `prepare()` (`:42-66`) only, U3 the tcp test body (`:245-306`). U4
  `story:kernel-single-backend-features-build` in `Taskfile.yml`: this story edits `check:vm` only,
  U4 adds a step to `check` (`:38-39`).
- **Safety fact:** nothing outside `spindle-qemu`'s own tests uses `StaticBinaries`
  (`git grep -n StaticBinaries`). Unproven.
- Not established: whether a release QEMU guest boots as the debug one does, and whether the
  nested `$CARGO` goes through the build pool.

## Delivered

Wave 40, unit U2, merged into wave/40 at abfc0ebe0 (unit c0d8d2a97, round 2 53a313729, adversary 6d8ad79a4). Adversary round 1 found one red case: a caller's own `SPINDLE_GUEST_BIN_DIR` overrode the value `check:vm` set through task env, so the build wrote one directory and the tests read another. Round 2 fixed it.

Changed from the plan, during the wave:

- The build step is its own task, `vm:guest-binaries`, which builds the four guest binaries once, release, musl. `check:vm` runs it, then sets `SPINDLE_GUEST_BIN_DIR` on the `cargo test` command line itself.
- `StaticBinaries::locate` runs before the KVM checks, so a missing binary is named with both tasks. The lookup does not check freshness, and `AGENTS.md` and its message say so. The Firecracker adversary's message names `task check:vm` too.
- QEMU guests now run as release builds. 34 of 34 QEMU cases pass with them on this host.
- Cold, the one step took 230 s against 449 s for the two builds the tests ran before. Warm, cargo takes 0.23 s.
- `task check:vm` itself cannot pass on this host, which has no Firecracker binary. Because `cargo test` runs without `--no-fail-fast`, that failure also hides the QEMU results. This is left to `story:vm-tests-under-the-runner-budget`.
