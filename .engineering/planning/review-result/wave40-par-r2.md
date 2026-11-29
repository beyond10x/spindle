---
format: aep.planning-md/3
id: review-result:wave40-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 40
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

Round 1 findings, both fixed:

- U6 against U1 on the PostgreSQL reading handle: a `depends_on` edge to U1 (small-view story :9); D4 (:76-80) cuts its worktree after U1 merges, and its 10-run measurement and mutant run with U1 in (:56-61). The wave page agrees (`wave-40.md:70-73`).
- U1 against U4's one-backend clippy gate: a `depends_on` edge to U4 (feed-turn-wait story :9); U4's two clippy commands are U1 acceptance lines (:66-68); D1 gates the `Turns` parameter on `postgres` (:77-79), and D2 gates the test constructor like its callers (:82-85). The wave page agrees (`wave-40.md:65-67`).

No new findings. Read: the 6 story files at 9047a7138, wave-40.md, the round 1 report, `aep plan artifact graph --format dot` and `aep plan artifact waves`, `Taskfile.yml` (:11-45, :234-237), the head of `CHANGELOG.md`, `spindle-qemu/tests/spindle-qemu/main.rs` and the module gates of `spindle-kernel/tests/spindle-kernel/main.rs`. Surfaces: 6 placed with cited files. Acceptance reads traced to a producer in the set: 4, each recorded by a `depends_on` edge. Of the 7 file overlaps in the set, 5 sit between pairs a `depends_on` edge orders; the other 2 (U2/U4 on `Taskfile.yml` in separate regions, U1/U5 on `CHANGELOG.md`) are named on the wave page.

Not established: where U4's new task definition goes in `Taskfile.yml` (only its call line is placed, :38-39; a definition beside `check:vm` :234 would touch U2's region, low risk). `wave-40.md:82` says U3 edits only `microvm.rs:245-306`, but U3's scope also edits `BOOT` :21, `console` :145 and `finished` :158-171; harmless because U3 is cut after U2 merges. Out of lane: whether U3's 20 runs of `task check:vm` fit the pool's 10-minute limit per job.
