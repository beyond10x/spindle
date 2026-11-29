---
format: aep.planning-md/3
id: story:firecracker-vm-cases-measured
kind: story
status: draft
title: A CI job runs the Firecracker VM cases and measures them
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

The Firecracker VM cases of `spindle-firecracker` run in a CI job on a runner with `/dev/kvm` and a
Firecracker binary, under `task check:vm`'s runner, and the job reports each case's time. The
45 s waits wave 41 set for them are measured there.

## Why

Found by wave 41's U1 adversary. CI runs only `off_linux::` of both VM crates, on macOS
(`.github/workflows/ci.yml:271-272`), and the Linux gate skips ignored tests, so no CI job runs a
Firecracker VM case. Wave 41 cut the Firecracker waits from 90 s and 180 s to 45 s
(`crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs`, `adversary.rs`,
`rally.rs:166`, where the mixed rally now plays both matches under one 45 s deadline) without a
host that could run them. The Firecracker launcher's own waits (namespace 10 s, API socket 10 s,
each API request up to 10 s) come before a case's 45 s wait.

## Acceptance

- A CI job runs `task check:vm` (or its test step) with `SPINDLE_FIRECRACKER` and
  `SPINDLE_FIRECRACKER_KERNEL` set, and every Firecracker case passes or is reported with its
  cause.
- The job prints the ten slowest tests, and each Firecracker case's time is in the story's report.
- The step ends within 120 s and no test runs over 60 s.
