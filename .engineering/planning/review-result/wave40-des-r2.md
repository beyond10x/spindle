---
format: aep.planning-md/3
id: review-result:wave40-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: needs-revision (one warning)

Finding:

- story:vm-tests-under-the-runner-budget (warning, introduced in 9047a7138): its acceptance hands the tcp pair's deadline to story:qemu-tcp-test-intermittent, and its runner change rewrites the `check:vm` line that story:vm-guest-binaries-built-by-check-vm rewrites, but no `depends_on` edge runs to either (draft :7-8 has only `serves`). A wave that picks this draft before U3 lands would change the tcp pair's `BOOT` waits with its 60 s bound (draft :24-27, :34-36).

Round 1 findings, both fixed:

- story:feed-turn-wait-under-long-hold: D1 gates the `Turns` parameter on `postgres` and keeps the `sqlite`-only signature (story :76-79). D2 gates the test constructor like its callers (:82-85; `mod tests` is `all(test, feature = "sqlite")`, sqlite.rs :3142). U4's clippy commands are acceptance lines (:66-68). Edge `depends_on: story:kernel-single-backend-features-build` (:9).
- story:qemu-tcp-test-intermittent: edge `depends_on: story:vm-guest-binaries-built-by-check-vm`. The measurement runs `task check:vm` on a tree with U2 in, and D5 gives the reason. D1 answers the `read_to_end` comment (probe.rs :97-105).

The third edge holds: U6 depends on U1 (small-view story :9, D4 :76-80). `Reader::list` (reader.rs :327) reads through `SharedReading::new` (postgres.rs :1459), and spindle-host's dev-dependency turns on the kernel's `postgres` feature (`crates/spindle-host/Cargo.toml:38-39`). No cycle; the longest chain is U4, U1, U6, plus U2, U3. Every edge has its reason in the body and on the wave page.

Read: the 6 artifacts, the draft, the wave page and the diff of 9047a7138, with `aep plan artifact relations`, `graph` and `validate`. 12 edges walked. Checked against the code at 9047a7138: sqlite.rs :1306, :1555-1561, :1804/:1821/:1897/:1906, :3142; probe.rs :82-108; spindle-qemu Cargo.toml :21; microvm.rs :21, :158-171 (`finished` has 6 callers); spindle-host postgres.rs :117-125; adversary_concurrent_reads.rs :241-249, :338-368; Taskfile.yml :38-39, :234-237, :312-330.

Not established: U5's `task generate:observe` also writes `crates/spindle-observe-api` and `ui/src/api/generated` (Taskfile.yml :312-317), which neither U5's Scope nor the wave page lists; whether `SO_LINGER` keeps the guarantee the `read_to_end` comment asked for when a segment is lost (the 20-run measurement settles it); whether a release QEMU guest boots as the debug one does.
