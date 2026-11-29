---
format: aep.planning-md/3
id: review-result:wave41-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 41 U1
relations:
- reviews: story:qemu-console-helper-built-once
- reviews: story:qemu-network-isolation-case-fast
- reviews: story:vm-tests-under-the-runner-budget
revision: 1
---
unit: W41 U1 (story:qemu-console-helper-built-once, story:qemu-network-isolation-case-fast, story:vm-tests-under-the-runner-budget); findings cover 077080dbd; case committed as a778b8502 on adv/w41-u1
verdict: CONFIRMED
cases: executed 74→75, red 14 (all 14 Firecracker cases, missing binary, as the story expects on this host; 0 QEMU); the added case is green on the tree and red on 2 Taskfile mutants
origin: introduced 5 / pre-existing 0 / undecided 0
wrote-outside-worktree: 20 paths (part 6)
needs-coordinator: none

## 1. Diff (077080dbd..a778b8502)

```
 .../tests/spindle-qemu/adversary_w41_u1.rs         | 138 +++++++++++++++++++++
 crates/spindle-qemu/tests/spindle-qemu/main.rs     |   2 +
 2 files changed, 140 insertions(+)
```

Both are test files. No implementation file touched.

## 2. Case added

`crates/spindle-qemu/tests/spindle-qemu/adversary_w41_u1.rs`,
`check_vm_runs_the_planned_test_step_under_its_120_s_bound`. Host-only, no VM, 0.07 s. It runs
`task check:vm` with a `cargo` stub and asserts two things:
- the test step's arguments are exactly the story's decided `nextest run --locked -p spindle-qemu
  -p spindle-firecracker --run-ignored all`;
- the step's parent process is `scripts/within.sh 120`.

It is green on the tree. A temporary probe (never committed; source in
`u1/mutant-probe.rs.txt`) runs the same check on a Taskfile copy with one mutant. It runs the
existing guard's assertions first, and they pass on both mutants.

Mutant `bound` (`within.sh 120` dropped):
```
the existing guard's assertions hold on mutant "bound": ["nextest", "run", "--locked", "-p", "spindle-qemu", "-p", "spindle-firecracker", "--run-ignored", "all"]
thread 'adversary_w41_u1::zz_mutant_probe' panicked at crates/spindle-qemu/tests/spindle-qemu/adversary_w41_u1.rs:120:5:
the test step of task check:vm does not run under `scripts/within.sh 120`; its parent is `/usr/local/bin/task --taskfile …/target/tmp/.tmpOAwnsy/Taskfile.yml check:vm`
     Summary [   0.137s] 1 test run: 0 passed, 1 failed, 40 skipped
```
Mutant `failfast` (`--fail-fast` added):
```
the existing guard's assertions hold on mutant "failfast": [..., "--run-ignored", "all", "--fail-fast"]
thread 'adversary_w41_u1::zz_mutant_probe' panicked at crates/spindle-qemu/tests/spindle-qemu/adversary_w41_u1.rs:115:5:
assertion `left == right` failed: the test step of task check:vm is not the planned `cargo nextest run --locked -p spindle-qemu -p spindle-firecracker --run-ignored all`
  left: [..., "--run-ignored", "all", "--fail-fast"]
 right: [..., "--run-ignored", "all"]
     Summary [   0.159s] 1 test run: 0 passed, 1 failed, 40 skipped
```
I also ran the `--fail-fast` step for real on this host:
```
  Cancelling due to test failure: 4 tests still running
     Summary [   0.012s] 16/75 tests run: 12 passed, 4 failed, 0 skipped
warning: 59/75 tests were not run due to test failure
```
Every QEMU VM case was lost behind the Firecracker failures. That is the defect the story was
written to fix.

## 3. Suite

`slot --here --timeout 30m sh u1/suite.sh` → `task check:vm`, exit 201 (the task exits 100 on the
Firecracker failures):
```
        PASS [   0.072s] (48/75) spindle-qemu::spindle-qemu adversary_w41_u1::check_vm_runs_the_planned_test_step_under_its_120_s_bound
     Summary [  12.188s] 75 tests run: 61 passed, 14 failed, 0 skipped
within: 12.518 s of 120 s, the command failed with status 100: cargo nextest run --locked -p spindle-qemu -p spindle-firecracker --run-ignored all
the ten slowest tests:
6.206 s  adversary::no_process_outside_the_launcher_receives_the_vm_network
6.158 s  microvm::a_qemu_instance_reports_over_vsock
5.041 s  adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged
4.505 s  rally::a_match_between_three_qemu_microvms_ends_with_a_winner
...
```
All 14 failures are `spindle-firecracker::spindle-firecracker` (no Firecracker on this host). Before
my case: 74 tests, from the implementor's `vmbudget/s3-check-vm.log`. Clippy
(`-p spindle-qemu --all-targets -D warnings`) passes and fmt is clean.

## 4. Findings

| # | file:line | finding | verdict | origin | severity |
|---|---|---|---|---|---|
| F1 | crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs:200 | The unit's guard stays green when the step gains `--fail-fast` (measured: 59/75 not run) or loses `within.sh 120`. Fix: take a778b8502. | CONFIRMED | introduced | warning |
| F2 | crates/spindle-qemu/tests/spindle-qemu/adversary.rs:283 | The console-byte case now depends on the probe's version, and it is not `#[ignore]`d. | CONFIRMED | introduced | note |
| F3 | AGENTS.md:138 | "A VM test's waits … stay within 55 s" is false for Firecracker once the launcher's own waits are counted. | INFEASIBLE | introduced | note |
| F4 | crates/spindle-firecracker/tests/spindle-firecracker/rally.rs:166 | The Firecracker 45 s cuts are measured nowhere, and no CI job runs a Firecracker VM case. | INFEASIBLE | introduced | note |
| F5 | crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs:5 | The module doc still says `task check:vm` runs `--include-ignored`; the step is now nextest. | CONFIRMED | introduced | note |

F1:
- What was measured: part 2.
- What reaches it: any edit to the `check:vm` step. `--fail-fast` brings back the story's own "Why" defect, and nothing in the gate fails.

F2:
- What was measured: with `SPINDLE_GUEST_BIN_DIR` pointing at the guest binaries left in `spindle-w40-qemutcp` (85c4f3257), the case fails at 3.0 s. The guest prints `error: unrecognized subcommand 'rawbyte'` and `spindle-init: exit code=2` (`u1/stale.log`). With this tree's binaries it passes in 2.9 s.
- What reaches it: `task check` on a KVM host runs this case without `vm:guest-binaries` (`check:the_tests_pass_within_the_budget`, no ignore). Four w40 worktrees on this host hold probes without `rawbyte`.
- Before the change the case built its own helper and did not depend on the probe. `AGENTS.md:145-148` documents the hazard, and the failure message names the cause, so this is a note.
- Fix if wanted: the case skips or fails naming a stale probe, or `task check` builds the guest binaries first.

F3, on the gap the implementor named:
- QEMU: the outcome holds. `namespace.rs:24` (10 s) runs once per launcher, on its first launch. Where a test's deadline starts after the launch, the worst case is 10 + 45 = 55 s. The pair, rally and vsock tests start their deadline before the launch.
- Firecracker, cases that start `BOOT_TIMEOUT` after `launch()` (`firecracker.rs:224`, `:340`, `:382`; `adversary.rs:288`, `:327`): one launch can take `namespace.rs:28` 10 s + `lib.rs:84` 10 s + 5 PUTs × `api.rs:10` 10 s per read before the 45 s wait starts.
- The 60 s per-test bound still holds, because the runner kills the test. What is lost is the test's own named failure.
- What reaches it: every launcher step would have to come close to its bound and still succeed. Nothing found reaches that. Firecracker cannot run here.

F4:
- What was measured: `.github/workflows/ci.yml` runs only `off_linux::` for both VM crates (`:271-272`, macOS). The Linux gate's `cargo nextest run --workspace` skips ignored tests.
- So the story's acceptance line "Shown only on CI or on a host with SPINDLE_FIRECRACKER" names a place that never runs these cases.
- `the_same_rally_placement_runs_on_qemu_and_on_firecracker` now plays a QEMU match (4.5 s measured) and a Firecracker match (never measured) under one 45 s deadline. Each match used to have 180 s.
- What reaches it: nothing, until a host has Firecracker.

## 5. Attacked, not broken

- **Can a thread left waiting on `Duration::MAX` leak QEMU?** No. My temporary probe started a real QEMU whose guest never ends (`serve`, no caller), moved the instance to a thread waiting `Duration::MAX`, and put the test to sleep. Result: `TIMEOUT [60.003s]`, then QEMU 724154 was gone and no process remained under the tree (`u1/hang.out`). QEMU and the namespace holder `cat` sit in the test's process group (pgid 724128), and both start with PDEATHSIG. The committed `Duration::MAX` case itself uses `true` as its stand-in QEMU.
- **The implementor's hang evidence is weaker than it looks.** It used the exit-7 guest (`vmbudget/s3-hang.diff`), which powers off by itself in about 3 s. Its "no QEMU left" could not have failed. The probe above is the version that can fail.
- **Can a slow leak beat `--within 3`?** No. The implementor's mutant went red at 2.81 s, before the guest's `call` started (boot takes about 3 s). Detection relies on frames sent while the guest boots, so the `--within` length does not matter. Nothing found that would leak later.
- **Is `within.sh 120` enough?** It does not stop the run; it fails the step after the run, the same as the main budget step. The hard bounds are nextest's 60 s kill per test and slot's 10 min limit. This run took 12.5 s of 120. Guarded now by a778b8502.
- **Wait sums.** QEMU waits stay within 55 s even with the launcher's waits counted (F3).
- **Acceptance greps.** All three find only what the stories allow.
- **`Until` readers.** The guards for a zero or sub-microsecond `SO_RCVTIMEO` hold (`sys.rs:75-80`).
- **The rawbyte probe case** asserts the exact bytes.

## 6. Paths written outside the worktree

All under `<local path>`:
- `U1-r1.md` (this report)
- `u1/` with: `build.log`, `case-alone.out`, `case-alone.sh`, `check-vm.log`, `clippy.log`, `commit-msg.txt`, `failfast.log`, `fresh.log`, `guest-binaries.log`, `hang.log`, `hang.out`, `hang.pid`, `hang-probe.rs.txt`, `hang.sh`, `mutant-probe.rs.txt`, `stale.log`, `suite.out`, `suite.sh`

Also: my first hang-probe run was not prefixed with `slot --here`, so the cargo shim sent it to `the build node` (slot job 26182). It built a mirror of this tree there, and the test failed at once with missing guest binaries. That mirror belongs to slot.

Inside the worktree: `target/`, built by `task vm:guest-binaries` and the test builds.

## 7. findings

```findings
- file: crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs
  line: 200
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the check:vm guard stays green when the test step gains --fail-fast (59/75 tests then not run, every QEMU VM case lost) or loses within.sh 120; adversary_w41_u1 in a778b8502 catches both
- file: crates/spindle-qemu/tests/spindle-qemu/adversary.rs
  line: 283
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the non-ignored console-byte case now needs a current spindle-qemu-probe and goes red under task check on a KVM host whose musl release directory holds an earlier probe (unrecognized subcommand 'rawbyte')
- file: AGENTS.md
  line: 138
  category: contract-drift
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the claim that each VM test's waits stay within 55 s does not count the Firecracker launcher's own waits (10 s + 10 s + 5 x 10 s before BOOT_TIMEOUT), though the runner's 60 s kill still bounds every test
- file: crates/spindle-firecracker/tests/spindle-firecracker/rally.rs
  line: 166
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the Firecracker 45 s cuts, including two matches under one 45 s deadline, are measured nowhere and no CI job runs a Firecracker VM case
- file: crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs
  line: 5
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the module doc still says task check:vm runs the tests with --include-ignored; it now runs cargo nextest --run-ignored all
```
