---
format: aep.planning-md/3
id: review-result:wave40-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 40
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

Read: all 6 ids with `aep plan artifact show`, the wave page, and the tree at fbb72b910 (Taskfile.yml `check`, `check:vm` and `docs-check`; `.github/workflows/ci.yml`; `sqlite.rs` `Turns`; the probe source; the qemu and firecracker test files; `metrics.rs`; the spindle-host test files).

Findings:

- story:small-view-writer-test-within-lane-bound (blocker): the acceptance caps only the command blocks at 8 s and does not cap the reset of 500 loans that runs first, so all of it can pass while the case still runs past 15 s; the tree says that reset costs one commit per loan, and 2,000 loans "took most of the case's 33 to 58 s" (story :36-39, `crates/spindle-host/tests/spindle-host/postgres.rs:117-118`).
- story:small-view-writer-test-within-lane-bound (blocker): no test slows the commands down to show that the deadline stops the blocks; the only check of the bound is "passes 10 runs in a row through the pool", a measurement, not a test, and not labelled as one (story :44).
- story:small-view-writer-test-within-lane-bound (warning): "a named minimum of commands" gives no number, and the acceptance does not say whether the verdict is fail or skip when the deadline leaves fewer (story :38-39).
- story:feed-turn-wait-under-long-hold (warning): no acceptance checks that each database question inside the feed wait takes a turn of its own; a change that drops those turns still passes the three named tests (story :25).
- story:vm-guest-binaries-built-by-check-vm (warning): `a_vm_test_without_the_guest_binaries_names_them` names neither which test its subprocess runs nor whether the new test is ignored, so a failure from missing binaries cannot be told from a missing KVM (story :59-62).
- story:request-histogram-operation-labels (warning): "`slot task docs-check` exits 0" is already true before the change and runs only `spindle-docs generate --check`, so nothing checks the change to `ess/domains/observe.yaml`, the docs or the regenerated `ess/generated` (story :80, `Taskfile.yml:268-271`).

No findings: story:kernel-single-backend-features-build, story:qemu-tcp-test-intermittent.

Not established: how much of the 15.7 s CI time was the reset and how much the blocks; whether "no network in tests" counts loopback TCP (U3's probe test binds 127.0.0.1). Outside this lane: U6 has no `## Scope` or `## Decided when scoped` section; the 20-run and 10-run measurements go through the pool although a measuring script runs without the `slot` prefix.
