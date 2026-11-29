---
format: aep.planning-md/3
id: review-result:wave40-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: approve

No findings. The three round 1 findings are fixed:

- story:vm-guest-binaries-built-by-check-vm: the dropped promise to locate the Firecracker binary and kernel is recorded as D5 (story :98-101), matching the first draft (ef3e53279).
- story:qemu-tcp-test-intermittent: the bar is 20 of 20 runs of `task check:vm`, and the unit is not green below it (story :62-66, D6 :89-90). `check:vm` runs `cargo test -p spindle-qemu -p spindle-firecracker -- --include-ignored` (`Taskfile.yml:237`), which covers the first draft's bar (fd5309386).
- story:vm-tests-under-the-runner-budget: it gives the tcp pair to U3 and leaves U3's deadline alone (draft :24-27, :35-36).

Coverage: 14 promises in the parents, 13 traced, 1 dropped on the record (U2 D5). No item claims anything outside its parent or the wave's Left out list (`wave-40.md:34-43`). No two items claim one outcome. U1 runs U4's clippy commands as a check (feed-turn-wait :66-68), and U6 shares the reading handle with U1 only through the order. `control-launches-microvms` only mentions `check:vm` as where its test runs.

Not established: U4's origin is in no committed artifact; `adversary.rs:269` compiles a `rustc` helper per test with no story; outside this lane, U3's 20 runs of `task check:vm` also run the Firecracker tests, which may skip or fail on a host without Firecracker.
