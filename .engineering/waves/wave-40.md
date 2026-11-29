# Wave 40

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. All stories serve vision:spindle.

Integration branch `wave/40`, forked from `main` after release 0.33.0 merges. The scopers read
96bde3947 (wave 39's head, PR 121); every line number in the stories is read there. Release 0.34.0
follows this wave: it changes the product.

## Selection

No story under an agreed epic is open: `epic:observe` and `epic:runtime-observability` have every
decomposed story implemented, and `epic:runtime-observability-depth` is still draft. As in waves 38
and 39, the coordinator picked the wave under the standing rule: test-budget fixes first, then the
next step of the observability chain.

- `story:feed-turn-wait-under-long-hold` (U1): a test-budget fix, drafted from wave 39's U3. A
  read in line for a turn of the PostgreSQL reading handle fails at 30 s while the read ahead of it
  may wait up to 120 s for the feed.
- `story:vm-guest-binaries-built-by-check-vm` (U2): a test-budget fix. The VM tests run 6 nested
  `cargo build` calls per `check:vm`, an expensive build inside the tests.
- `story:qemu-tcp-test-intermittent` (U3): a test-budget fix. The tcp pair failed once in six runs,
  and its failure kept no console.
- `story:kernel-single-backend-features-build` (U4): a gate gap, drafted from wave 39's U3.
  `spindle-kernel` does not build with one backend alone, and no gate builds that.
- `story:request-histogram-operation-labels` (U5): the next step of
  `epic:runtime-observability-depth` after `story:store-and-kernel-durations` (wave 39).
- `story:small-view-writer-test-within-lane-bound` (U6): a test-budget fix, drafted from the
  release 0.33.0 pull request, whose PostgreSQL job failed with 215 of 215 passed because
  `spindle-host` `postgres::reading_a_small_view_does_not_make_the_writer_pay` took 15.7 s
  against the lane's 15 s bound (4.2 s locally, 5.0 s on wave 39's pull request).

Left out:

- `story:admission-durations`: the next observability step after U5. Its hook decision is open and
  its Scope lacks CHANGELOG and docs. It touches `metrics.rs` and `families.json` like U5.
- `story:telemetry-frame-capacity`: no specification in the repository reaches the frame limit
  today.
- `story:view-read-families`: its line numbers are stale and it names no test file. It also
  touches `metrics.rs` and `families.json`.
- `story:egress-tests-steady-under-load`: stale. The 10 s lane wait it names is gone (the lane's
  egress tests wait 20 s or 30 s). It is to be rewritten before a wave takes it.

New draft from scoping: `story:vm-tests-under-the-runner-budget`. `check:vm` runs `cargo test`,
which kills no test at 60 s, and the tcp pair can wait 180 s (`BOOT` 90 s for each microVM).
U3 brings that test under one 50 s deadline. The runner change for the whole step is that draft.

Each story was scoped by one `story-scoper`. Each story's `## Scope` holds its surface and its
`## Decided when scoped` the options taken (every default A).

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:feed-turn-wait-under-long-hold` | `crates/spindle-kernel/src/sqlite.rs` (the reading handle's `Turns`, `LogStore::published`, the five feed reads, `:1306-1651`; the callers of `published` at `:1804`, `:1821`, `:1897` and `:1906`; its `mod tests`), `crates/spindle-kernel/tests/spindle-kernel/postgres.rs`, `CHANGELOG.md` |
| U2 | `story:vm-guest-binaries-built-by-check-vm` | `Taskfile.yml` (`check:vm`, `:234-237`), `crates/spindle-qemu/src/static_build.rs`, `crates/spindle-qemu/tests` (`support/rally.rs`, `microvm.rs` `prepare()` `:42-66`, `adversary.rs`, a new `guest_binaries.rs` and its `mod` line in `main.rs`), `crates/spindle-firecracker/tests/spindle-firecracker` (`rally.rs`, `firecracker.rs`, `adversary.rs`, `adversary_rally.rs`), `AGENTS.md` |
| U3 | `story:qemu-tcp-test-intermittent` | `crates/spindle-qemu/src/bin/probe.rs`, `crates/spindle-qemu/tests/spindle-qemu/microvm.rs` (the tcp test, `:245-306`), a new `tests/spindle-qemu/probe.rs` and its `mod` line in `main.rs` |
| U4 | `story:kernel-single-backend-features-build` | `crates/spindle-kernel/src/sqlite.rs` (`:45`, `:152-154` only), `crates/spindle-kernel/tests/spindle-kernel/main.rs` and test modules, `Taskfile.yml` (`check`, `:38-39`) |
| U5 | `story:request-histogram-operation-labels` | `crates/spindle-ingress` (`observe.rs`, `observe/metrics.rs`, `listener.rs`, `surface.rs`, tests), `ess/fixtures/observe/metrics/families.json`, the CLI's observe and prometheus tests, `ess/domains/observe.yaml`, `ess/generated`, docs, `CHANGELOG.md` |
| U6 | `story:small-view-writer-test-within-lane-bound` | `crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs` (`joins` `:249-292`, `assert_not_paid_for` `:315-324`, `small_view_not_paid_for` `:338-346`, the memory cases `:331` and `:351`), `crates/spindle-host/tests/spindle-host/postgres.rs` (`:117-125`) |

Three orderings, each a `depends_on` edge in the store, after plan critic round 1:

- U1 after U4. Both edit `sqlite.rs`, and U4 adds the one-backend clippy gate that U1's new code
  must pass (the `postgres`-only `Turns` in `published`, the test constructor). U1's worktree is
  cut from `wave/40` once U4 is merged.
- U3 after U2. U3's 20-run measurement boots the guest binaries U2's step builds. U3's worktree
  is cut from `wave/40` once U2 is merged.
- U6 after U1. U6's PostgreSQL case reads through the kernel's PostgreSQL reading handle
  (`Reader::list`, `crates/spindle-host/src/host/reader.rs:327`, to
  `crates/spindle-kernel/src/postgres.rs:1459`), whose turns U1 rewrites. U6's worktree is cut
  from `wave/40` once U1 is merged, and its 10-run measurement runs at the wave gate.

U2, U4 and U5 start at once. The shared files, each in a declared region:

- U1 and U4 both edit `crates/spindle-kernel/src/sqlite.rs`. U4 edits only the `FEED_PAGE` cfg
  (`:152-154`) and the import at `:45`. U1 edits the feed reads and the reading handle
  (`:1306-1651`), the callers of `published` (`:1804`, `:1821`, `:1897`, `:1906`) and the
  module's tests. The order above removes the overlap in time.
- U2 and U3 both edit `crates/spindle-qemu/tests/spindle-qemu/microvm.rs`. U2 edits `prepare()`
  (`:42-66`) only. U3 edits the tcp test body (`:245-306`) only, and does not touch `Taskfile.yml`.
  Both add a `mod` line to `crates/spindle-qemu/tests/spindle-qemu/main.rs` (`guest_binaries`,
  `probe`).
- U2 and U4 both edit `Taskfile.yml`. U2 edits `check:vm` (`:234-237`). U4 adds one task and one
  line to `check` (`:38-39`).
- U1 and U5 append to `CHANGELOG.md` under `[Unreleased]` (U1 under `### Fixed`, U5 under
  `### Changed`); the later merge keeps both sides. U2, U3, U4 and U6 change tests and the gate
  only and write no CHANGELOG entry.
- U6 and U1 share no file. They share the reading handle, through the order above.

Merge order: U4, U1, U2, U5, then U3 (cut after U2) and U6 (cut after U1). U4 goes first because
it is the smallest edit of `sqlite.rs` and changes the gate that every later merge runs. No unit
but U5 changes the `spindle.observe` model or its generated projections.
