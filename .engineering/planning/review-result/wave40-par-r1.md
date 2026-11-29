---
format: aep.planning-md/3
id: review-result:wave40-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: needs-revision

Read: the 6 artifacts and the wave page (`aep plan artifact show`, `graph`), and the code at `Taskfile.yml` (:20-39, :234-237), `sqlite.rs` (gates, `published`, `SharedReading`, `Turns`, test-module gates), `spindle-kernel/tests/spindle-kernel/main.rs`, `spindle-qemu/tests/spindle-qemu/main.rs` and `microvm.rs` (:1-175, :245-306), the U6 test and `reader.rs`, `CHANGELOG.md` `[Unreleased]`, `spindle-host/Cargo.toml`. Surfaces: 6 cited. Acceptance reads traced to a producer in the set: 3 (U6 on U1, U4's gate on U1's code, U3's measurement on the guest build U2 replaces); no `depends_on` edge records them. The declared file collisions check out and are named in both bodies.

Findings (both warnings, inferred surfaces):

- story:small-view-writer-test-within-lane-bound: its PostgreSQL acceptance (10 lane runs under 10 s, a mutant of the reading handle) times `Reader::list` through the kernel's PostgreSQL `SharedReading` and its `Turns`, which story:feed-turn-wait-under-long-hold rewrites (D1), yet neither body names the other and the wave page says U6 shares nothing. Needs an ordering edge to U1, or a line saying U6's measurement and mutant run on the tree with U1 merged (story :42, :44; feed-turn-wait :63; wave-40.md :63; reader.rs :372; postgres.rs :1459).
- story:feed-turn-wait-under-long-hold: D1 puts the postgres-only `Turns` into the signature of `LogStore::published`, built with either backend, and D2's `#[cfg(test)]` `SharedReading` constructor has no caller with `postgres` alone because `mod tests` is gated `all(test, feature = "sqlite")`; its code must pass the one-backend `-D warnings` clippy step that story:kernel-single-backend-features-build adds and merges first, and neither body says so. Fix: an ordering edge U1 after U4, or U4's two clippy commands in U1's acceptance (story :63, :68; kernel-single-backend :38, :40; sqlite.rs :1306, :1423, :1429, :1555, :3142).

Not established: where U2's `a_vm_test_without_the_guest_binaries_names_them` lives (a new module adds a line to `spindle-qemu/tests/spindle-qemu/main.rs`, where U3 adds `mod probe;`); the merged tree's guests are not re-measured after U2 (low risk). Out of lane: D1 also changes the callers of `published` at sqlite.rs :1804, :1821, :1897, :1906, which no other unit edits.
