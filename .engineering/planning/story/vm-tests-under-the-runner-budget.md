---
format: aep.planning-md/3
id: story:vm-tests-under-the-runner-budget
kind: story
status: implemented
title: The VM tests run under the runner's 60 s kill
relations:
- serves: vision:spindle
- depends_on: story:vm-guest-binaries-built-by-check-vm
- depends_on: story:qemu-tcp-test-intermittent
- depends_on: story:qemu-network-isolation-case-fast
scope:
- confidence: inferred
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/rally.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w41_u1.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/main.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/microvm.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/rally.rs
- confidence: cited
  path: crates/spindle-qemu/tests/support/rally.rs
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T07:00:15Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "proposed", to: "active", at: "2026-11-29T07:00:15Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "active", to: "implemented", at: "2026-11-29T08:26:27Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":6}}}
---
## Outcome

`task check:vm` runs the VM tests of `spindle-qemu` and `spindle-firecracker` through
`cargo nextest run` on the default profile. That profile kills a test at 60 s and counts it as
failed, and the step prints its ten slowest tests. Every VM test's waits, added up in the order
the test runs them, stay under 60 s.

## Why

Found by wave 40's scoper of `story:qemu-tcp-test-intermittent`. `check:vm` runs `cargo test
--locked -p spindle-qemu -p spindle-firecracker -- --include-ignored` (`Taskfile.yml:250`). That
runner kills no test, so the 60 s bound per test does not hold there. It also runs without
`--no-fail-fast`, so on a host without Firecracker the failing Firecracker binary can hide the QEMU
results (wave 40, U2's report).

Waits over 60 s, read at 9d9bfe85d:

- `BOOT` 90 s: `crates/spindle-qemu/tests/spindle-qemu/microvm.rs:21` (used by `finished`
  `:154-166`, `:552`, `:820`, `:828`) and `adversary.rs:20` (`:301`)
- `BOOT_TIMEOUT` 90 s: `crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs:25` and
  `adversary.rs:17`
- `MATCH_WITHIN` 180 s and `PLAYER_ENDS_WITHIN` 60 s, in sequence (`:227`, `:243`):
  `crates/spindle-qemu/tests/support/rally.rs:21`, `:23`. Both crates' rally tests include it
  through `#[path]`.
- the pid-file wait of 180 s: `crates/spindle-qemu/tests/spindle-qemu/adversary.rs:408`
- the helper-launch wait of 60 s:
  `crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs:479`

The tcp pair `two_qemu_instances_reach_each_other_over_tcp` keeps its 50 s deadline from wave 40
(`microvm.rs` `PAIR` `:315`) and is not changed here.

## Decided when planned

- `check:vm` runs `cargo nextest run --locked -p spindle-qemu -p spindle-firecracker --run-ignored
  all` on the **default** profile, after `vm:guest-binaries`, with `SPINDLE_GUEST_BIN_DIR` on the
  command as now. It prints the slowest tests through `test:slowest` (`Taskfile.yml:83-88`), as
  `check:the_tests_pass_within_the_budget` does (`:77-81`). No `vm` profile is added:
  `scripts/gate-scripts.adversary-test.sh:217-219` fails unless the default profile holds the only
  `slow-timeout` in `.config/nextest.toml`. The default profile has `fail-fast = false`, so every
  VM test runs and reports.
- Each VM test's waits are cut so that they add up to at most 55 s in the order the test runs
  them. A wait for several microVMs in turn shares one deadline.
- The bound stays 60 s. If the QEMU rally (`crates/spindle-qemu/tests/spindle-qemu/rally.rs:11`,
  three microVMs) does not finish within it, that is reported as a measured finding with its
  times, and the rally is split into cases that each fit. The bound is not raised and no test gets
  a longer timeout.
- The child processes that sleep 300 s (`crates/spindle-qemu/tests/spindle-qemu/adversary.rs:388`)
  and 600 s (`crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs:451`) are the bodies
  of processes the tests kill. They are not waits, and they stay.
- The guest commands `exchange --timeout 600` of the Firecracker cases
  `a_killed_launcher_leaves_no_firecracker_running` (`crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs:444`)
  and the `dropped` case (`:523`) run inside microVMs that the test kills or drops; the guest
  waits, the test does not. The `from_secs` grep does not see them, because they are strings. They
  are bounded by the test's own waits, which this story cuts to at most 55 s, and they stay at
  600 s so that the guest is still running when the test kills it.

## Acceptance

Shown on a host with `/dev/kvm` and QEMU and without Firecracker:

- `task check:vm` runs the QEMU VM tests through `cargo nextest run` with the default profile's
  60 s kill, and prints the ten slowest. Every QEMU case passes, and each Firecracker case fails
  naming the missing binary and is listed. The task exits non-zero because of those failures, and
  its output is reported.
- `git grep -n -E 'from_secs\((6[1-9]|[7-9][0-9]|[1-9][0-9]{2,})\)' crates/spindle-qemu/tests
  crates/spindle-firecracker/tests` finds only the two child sleeps named above. The constants
  `BOOT`, `BOOT_TIMEOUT`, `MATCH_WITHIN` and `PLAYER_ENDS_WITHIN` and the wait at `adversary.rs:408`
  are each at most 55 s, and a test that runs several in sequence shares one deadline of at most
  55 s.
- `git grep -n -E -- '--(timeout|within) [0-9]{3,}' crates/spindle-qemu/tests
  crates/spindle-firecracker/tests` finds only the two guest commands `exchange --timeout 600`
  (`crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs:444`, `:523`), whose
  microVMs the test kills.
- In 5 QEMU VM runs (`cargo nextest run -p spindle-qemu --run-ignored all` under `slot --here`),
  every case passes, the slowest is under 60 s, and each run's ten slowest are reported.
- A QEMU VM test made to hang by a `std::thread::sleep` of 600 s in the test body, after its
  microVM launched and before any of the test's own waits, is killed by the runner at 60 s and
  counted as failed in `task check:vm`'s output, and no QEMU process of that test is left running
  afterwards. The hang has no test-side wait, so only the runner's kill can end it. It is shown
  once, its output reported, then reverted.
- The report holds one table row per VM test of both crates: each wait it can run in order on
  its failure path (constants, fixed sleeps such as `adversary.rs:422`, and waits computed at run
  time such as `:428`), and their sum. Every sum is at most 60 s. The orphan test
  (`adversary.rs:408`, `:422`, `:428`) is one of the rows.
- `AGENTS.md`'s VM tests paragraph (`:125-141`) names the runner and the 60 s kill.

Shown only on CI or on a host with `SPINDLE_FIRECRACKER` and `SPINDLE_FIRECRACKER_KERNEL`, and not
in this wave: that the Firecracker cases pass with the shortened waits. The Firecracker waits are
changed in the same way as the QEMU ones, and the grep above covers them.

## Scope

Derived 2026-11-29 by `story-scoper` at 9d9bfe85d. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `Taskfile.yml` `check:vm` and the wait constants of the `spindle-qemu` and
  `spindle-firecracker` VM tests — cited
- **Files:** `Taskfile.yml:246-250` `check:vm`; `:250` runs `cargo test` with no kill and without
  `--no-fail-fast` — cited
- **Files:** `Taskfile.yml:77-81` `check:the_tests_pass_within_the_budget` and `:83-88`
  `test:slowest`, the pattern `check:vm` reuses — cited
- **Files:** `.config/nextest.toml:1-5` `[profile.default]`, `slow-timeout = { period = "30s",
  terminate-after = 2 }`, `fail-fast = false` — cited, read only
- **Files:** `scripts/gate-scripts.adversary-test.sh:217-219`, read only — cited
- **Files:** `crates/spindle-qemu/tests/spindle-qemu/microvm.rs` (`BOOT` `:21`, `finished`
  `:154-166`, callers `:200`, `:229`, `:506`, `:848`, `:552`, `:820`, `:828`) — cited
- **Files:** `crates/spindle-qemu/tests/spindle-qemu/adversary.rs` (`BOOT` `:20`, `:301`, `:408`) — cited
- **Files:** `crates/spindle-qemu/tests/support/rally.rs` (`:21`, `:23`, `:227`, `:243`),
  `crates/spindle-qemu/tests/spindle-qemu/rally.rs:11`,
  `crates/spindle-firecracker/tests/spindle-firecracker/rally.rs:129`, `:147` — cited
- **Files:** `crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs` (`BOOT_TIMEOUT`
  `:25`, `:156`, `:327`, `:544`, `:556`) and `adversary.rs` (`:17`, `:255`, `:282`, `:479`) — cited
- **Documents:** `AGENTS.md:125-141`, `CHANGELOG.md` — inferred
- **Would collide with:** `story:qemu-console-helper-built-once` and
  `story:qemu-network-isolation-case-fast` (`adversary.rs`); all three are one unit, and this story
  comes last
- **Safety fact:** the default nextest profile already kills a test at 60 s, and the budget step
  already reads its JUnit report for the ten slowest (`.config/nextest.toml:3`,
  `Taskfile.yml:79-88`), so `check:vm` needs a runner swap and no new profile — step 2, unproven

## Delivered

Wave 41, unit U1 (third of three stories on one branch), merged into wave/41 at cc081723c (unit 077080dbd, round 2 09ec1602b, adversary a778b8502). The adversary found no red QEMU case. Its case, carried, fails when the step gains `--fail-fast` (59 of 75 tests then not run) or loses `within.sh 120`.

Changed from the plan, during the wave:

- `check:vm` builds with `--no-run`, then runs `cargo nextest run --run-ignored all` on the default profile under `scripts/within.sh 120`.
- `BOOT`, `BOOT_TIMEOUT` and `MATCH_WITHIN` are 45 s; the other waits are 40 s or less, except the tcp pair's 50 s. The largest sum of a test's own waits is 52.05 s. The QEMU rally takes 3.7 to 5.1 s, so it was not split.
- The `Duration::MAX` case waits for its answer on a thread for at most 10 s.
- `AGENTS.md` says that only a test's own waits stay within 55 s, and names the launchers' waits on top of them. The bound is the runner's 60 s kill.
- On this host the 14 Firecracker VM cases fail naming the missing binary. No CI job runs a Firecracker VM case, so the 45 s Firecracker waits are not measured. This is filed as `story:firecracker-vm-cases-measured`.
