---
format: aep.planning-md/3
id: review-result:wave40-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 40 U2
relations:
- reviews: story:vm-guest-binaries-built-by-check-vm
revision: 1
---
unit: wave 40 U2 story:vm-guest-binaries-built-by-check-vm; findings cover c0d8d2a97 (my case on top: 6d8ad79a4, branch adv/w40-u2)
verdict: NEEDS-CHANGE
cases: executed 41→42, red 1
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 9 paths (part 6)
needs-coordinator: none

## 1. Diff

`git --no-pager diff --stat c0d8d2a97..HEAD`:

```
 .../tests/spindle-qemu/guest_binaries.rs           | 90 ++++++++++++++++++++++
 1 file changed, 90 insertions(+)
```

Test file only. Working tree clean after commit 6d8ad79a4 (`b10x-gates bot -- commit`).

## 2. Case added

`crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs:184`
`guest_binaries::check_vm_points_the_tests_at_the_binaries_it_built_whatever_the_caller_set`

- Runs `task --taskfile <root>/Taskfile.yml check:vm` with a `cargo` stub first on PATH. The stub
  builds nothing and records the `SPINDLE_GUEST_BIN_DIR` that the `cargo test` step sees.
- Control (green): with no caller variable, the test step sees
  `<root>/target/x86_64-unknown-linux-musl/release`.
- Attack (red): with the caller's `SPINDLE_GUEST_BIN_DIR=<other dir>`, the test step sees the
  caller's directory. The build step still writes `<root>/target/...`.
- The case skips if `task` is not on PATH. It runs in 0.2 s and starts no build.
- Status now: red.

Run of this case alone, written before anything else ran
(`SLOT_TIMEOUT=20m cargo nextest run --locked -p spindle-qemu --test spindle-qemu --no-capture -E 'test(=guest_binaries::check_vm_points_…)'`, on the build node):

```
thread 'guest_binaries::check_vm_points_the_tests_at_the_binaries_it_built_whatever_the_caller_set' (2451087) panicked at crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs:199:5:
assertion `left == right` failed: with the caller's SPINDLE_GUEST_BIN_DIR=<local path> the VM tests read a directory the build did not write
  left: "<local path>
 right: "<local path>
        FAIL [   0.224s] (1/1) spindle-qemu::spindle-qemu guest_binaries::check_vm_points_the_tests_at_the_binaries_it_built_whatever_the_caller_set
     Summary [   0.224s] 1 test run: 0 passed, 1 failed, 32 skipped
exit=100
```

Independent check of the cause, with task 3.54.0 and a two-line Taskfile in scratch:
`task t` prints `seen=<ROOT_DIR>/target/x`, and `SPINDLE_GUEST_BIN_DIR=/elsewhere task t` prints
`seen=/elsewhere`. Task's `env:` does not override a variable the caller already has.

## 3. Suite runs (after the case existed)

The tests of the two touched crates, on the build node:

```
== after (all cases)
SLOT_TIMEOUT=20m cargo nextest run --locked -p spindle-qemu -p spindle-firecracker --no-fail-fast
    Starting 42 tests across 8 binaries (27 tests skipped)
        FAIL [   0.173s] (42/42) spindle-qemu::spindle-qemu guest_binaries::check_vm_points_the_tests_at_the_binaries_it_built_whatever_the_caller_set
     Summary [   0.184s] 42 tests run: 41 passed, 1 failed, 27 skipped
after exit: 100
== before (adversary case deselected: -E 'not test(=guest_binaries::check_vm_points_…)')
     Summary [   0.188s] 41 tests run: 41 passed, 28 skipped
before exit: 0
```

VM run on this KVM host:
`slot --here --timeout 30m sh <scratch>/vm-run.sh`. It runs the check:vm build line, then
`cargo nextest run -p spindle-qemu --test spindle-qemu --run-ignored all`, then the Firecracker
`adversary_rally::` cases with `--run-ignored all`.

```
    Finished `release` profile [optimized] target(s) in 3m 16s
guest build: 196 s
    Starting 33 tests across 1 binary
        PASS [   4.630s] (26/33) spindle-qemu::spindle-qemu microvm::a_qemu_microvm_instance_boots_and_runs_b10x_spindle
        PASS [   5.101s] (32/33) spindle-qemu::spindle-qemu rally::a_match_between_three_qemu_microvms_ends_with_a_winner
        PASS [  34.913s] (33/33) spindle-qemu::spindle-qemu adversary::no_process_outside_the_launcher_receives_the_vm_network
     Summary [  34.913s] 33 tests run: 32 passed (1 slow), 1 failed, 0 skipped
        FAIL [   0.131s] (16/33) spindle-qemu::spindle-qemu guest_binaries::check_vm_points_the_tests_at_the_binaries_it_built_whatever_the_caller_set
qemu nextest exit: 100
     Summary [   0.005s] 2 tests run: 2 passed, 22 skipped
firecracker adversary_rally exit: 0
```

All 32 other QEMU cases pass on the release guests, including every boot case and the QEMU rally.
The only failure is the adversary case. `no_process_outside_the_launcher_receives_the_vm_network`
takes 34.9 s: under the 60 s bound but over 5 s. The unit did not change that test.

## 4. Findings

F1. NEEDS-CHANGE, introduced. `Taskfile.yml:237`.
- Measured: `check:vm` sets `SPINDLE_GUEST_BIN_DIR` through the task's `env:`, which loses to the
  caller's environment. A caller who already has the variable gets this run: the build writes
  `<root>/target/x86_64-unknown-linux-musl/release`, and the VM tests read the caller's directory.
  That directory may hold stale binaries, or none. With none, the 4 QEMU adversary VM cases skip
  and pass. The red case is at `guest_binaries.rs:199`.
- This contradicts what the unit wrote: AGENTS.md:132 and CHANGELOG.md:12 say the task "sets
  `SPINDLE_GUEST_BIN_DIR` to where they are".
- What reaches it: any caller that exports the variable. Before this unit,
  `firecracker.rs` told users to "build … or set SPINDLE_GUEST_BIN_DIR". Nothing in the repository
  sets it today.
- Fix: put the variable on the test command, which overrides the caller's value:
  `- SPINDLE_GUEST_BIN_DIR={{.ROOT_DIR}}/target/... cargo test …`. Better, take the directory
  from `cargo metadata`'s `target_directory`, so a `CARGO_TARGET_DIR` or `build.target-dir` does
  not split the build from the tests either. No one sets those on this host or on the build node, which I
  checked with an `env` probe in a slot job of each.

F2. NEEDS-CHANGE, introduced, judgement. `crates/spindle-qemu/src/static_build.rs:56`, and the
same check in `rally.rs` `guest_binaries()` and `firecracker.rs` `host()`.
- Measured, by reading the code: `locate`/`in_dir` accept any existing file. Nothing compares a
  binary with its sources.
- Before this unit, every QEMU VM run rebuilt the guests, and the rally doc said the binaries were
  "always those of the tree under test". The unit deleted that sentence.
- Now any VM run outside `task check:vm` silently boots whatever the last build left in
  `target/x86_64-unknown-linux-musl/release`. That covers `cargo test -- --include-ignored`,
  `cargo nextest --run-ignored all`, and `slot --here task check` on a KVM host, where the 4
  adversary cases are not ignored. After an edit to the probe, init or `b10x-spindle`, such a run
  tests the old binaries.
- What reaches it: the documented way to run the VM cases here without the Firecracker failures.
  The wave brief itself says to run the QEMU cases with nextest `--run-ignored all` under
  `slot --here`, not through the task.
- No failing case: the story states no freshness requirement, so a case would encode a design of
  mine.
- Fix options: the task's build writes a stamp holding `git rev-parse HEAD` plus a hash of
  `git diff`, and `locate` compares it. Or `locate` refuses a binary older than the newest file
  under its crate's `src/`. Or AGENTS.md says plainly that a run outside the task boots whatever is
  there.

F3. CONFIRMED, introduced, note. `crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs:210`.
- AGENTS.md:133 says a VM test "fails naming the missing path and `task check:vm`". The
  Firecracker adversary `host()` panics with `NEEDS_A_VM: <path> is missing`, which does not name
  the task.
- What reaches it: a host with KVM, Firecracker and its kernel, but no guest binaries. On this host
  the earlier `/dev/kvm` and Firecracker checks fire first.
- Fix: make that message name `task check:vm`, or narrow the sentence in AGENTS.md.

## 5. Attacked, not broken

- Debug→release switch: all 18 QEMU boot, rally and adversary VM cases pass on release guests.
  The probe and init have no `debug_assertions`, `debug_assert` or overflow-dependent code.
- Nested builds: no `Command::new(&cargo)`, `"CARGO"`, `"cargo"` or `StaticBinaries::build` under
  either crate's tests. No build.rs in `spindle-qemu` or `spindle-firecracker`. `spindle-cli`'s
  build.rs only embeds the UI panel. The one remaining compiler call is the `rustc` helper at
  `adversary.rs:265`, which D4 leaves out of scope.
- Missing or partial `SPINDLE_GUEST_BIN_DIR`: every missing binary is named, and the QEMU lookup
  runs before the KVM checks. Both new cases and the Firecracker
  `missing_guest_binaries_do_not_pass_the_firecracker_rally_case` pass on this KVM host.
- Weak tests in the unit's new cases: none. A renamed or unmatched case fails both: the
  "skipped:" count must be 4, and the boot case must fail.
- `task check` (nextest, not ignored) needs no binaries: the 4 adversary VM cases skip, and on the
  node they skip on KVM anyway. The only exposure is F2.
- Firecracker path: `requirements()` and the rally `firecracker()` collect every missing binary,
  and the default directory matches the task's. Firecracker cannot run on this host.
- Cold guest build here took 196 s, consistent with the claimed 230 s.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path> (slot refused it; the suite was run as direct cargo calls)
- <local path>
- <local path>
- <local path>
- <local path>
- <local path> (this report)
- the slot mirror of this worktree on the build node, which slot created and owns

The worktree's own `target/` now holds a cold build, including the release musl guests.

## 7. Findings block

```findings
- file: Taskfile.yml
  line: 237
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: check:vm sets SPINDLE_GUEST_BIN_DIR through task env, which a caller's own value overrides, so the build writes one directory and the VM tests read another (red case guest_binaries.rs:199)
- file: crates/spindle-qemu/src/static_build.rs
  line: 56
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the lookup accepts any existing file, so a VM run outside task check:vm silently boots guest binaries older than the tree, where the removed per-test build guaranteed fresh ones
- file: crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs
  line: 210
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: AGENTS.md now says every VM test names task check:vm for a missing guest binary, but the Firecracker adversary host() message does not
```
