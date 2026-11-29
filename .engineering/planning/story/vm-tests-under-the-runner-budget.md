---
format: aep.planning-md/3
id: story:vm-tests-under-the-runner-budget
kind: story
status: draft
title: The VM tests run under the runner's 60 s kill
relations:
- serves: vision:spindle
- depends_on: story:vm-guest-binaries-built-by-check-vm
- depends_on: story:qemu-tcp-test-intermittent
revision: 3
---
## Outcome

`task check:vm` runs the VM tests of `spindle-qemu` and `spindle-firecracker` under a runner that
kills a test at 60 s and counts it as failed, and the step prints its ten slowest tests. No VM test
waits longer than 60 s in all.

## Why

Found by wave 40's scoper of `story:qemu-tcp-test-intermittent`. `check:vm` runs `cargo test`
(`Taskfile.yml:237`), which kills no test, so the 60 s bound per test does not hold there.
`microvm.rs` waits `BOOT` (90 s, `crates/spindle-qemu/tests/spindle-qemu/microvm.rs:21`) for each
microVM in turn (`finished` `:158-171`).

The tcp pair `two_qemu_instances_reach_each_other_over_tcp` is not this story's: U3 of wave 40
(`story:qemu-tcp-test-intermittent`) gives that test its own deadline of at most 50 s. This story
covers the step's runner and every other VM test of `spindle-qemu` and `spindle-firecracker`,
which still wait up to `BOOT` and run under a runner with no kill.

## Acceptance

- `check:vm` runs the VM tests through `cargo nextest run`, or a runner that does the same, with
  the 60 s kill of the default profile (`.config/nextest.toml`), including the ignored tests, and
  prints the ten slowest.
- `git grep -n 'from_secs(90)'` under `crates/spindle-qemu/tests` and
  `crates/spindle-firecracker/tests` finds no wait over 60 s. The tcp pair's deadline is U3's of
  wave 40 and is not changed here.
- A VM test made to hang is killed at 60 s and counted as failed (shown once, then reverted).
