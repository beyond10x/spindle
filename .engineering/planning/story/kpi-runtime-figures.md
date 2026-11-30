---
format: aep.planning-md/3
id: story:kpi-runtime-figures
kind: story
status: implemented
title: The runtime cost of two fixed workloads is counted exactly and held by the baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: Cargo.lock
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-host/Cargo.toml
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/figures
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/figures.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: inferred
  path: crates/spindle-kernel/Cargo.toml
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: cited
  path: crates/spindle-kpi-api
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: ess/domains/kpi-runtime.yaml
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ess/kpi/runtime.json
- confidence: cited
  path: kpi/baseline/runtime.json
- confidence: inferred
  path: kpi/baseline/test.json
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: cited
  path: ui/src/api/generated
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T04:18:38Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-30T04:18:39Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-30T08:23:35Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# The runtime cost of two fixed workloads is counted exactly and held by the baseline

## Outcome

Two fixed workloads run in-process on the memory and SQLite stores, with a manual clock, and their
cost is counted exactly, the same number on every run and every machine:

- rally: the match `crates/spindle-host/tests/spindle-host/rally.rs:45-` plays (`OpenMatch`, then the
  `tick` binding until a winner, `ManualClock`), on `examples/rally/ess`;
- notes: a fixed sequence of commands on `crates/spindle-control/tests/fixtures/notes` (D2).

For each workload, figures of lane `runtime`, job `gate`, kind `exact`, tolerance 0:
`commands` (commands run), `store_rows` and `store_bytes` (the `store.rows_written` and
`store.bytes_written` counters a `CountingStore` keeps, `crates/spindle-telemetry/src/kernel.rs:53-66`,
read through `Host::counters`, `crates/spindle-host/src/host.rs:2181`), `host_turns` (D3),
`envelopes` and `envelope_bytes` (D4), `allocations` (D5). One more figure,
`runtime.bulk_write.log_calls`: the blocking log calls of renewing 24 rows in one bulk write, today
held only as `assert!(all <= 6)` (`crates/spindle-kernel/src/sqlite.rs:3403-3421`).

The 13 figures are declared by `story:kpi-catalogue-specified` (variants of
`spindle.kpi_runtime.Figure`, entries of `ess/kpi/runtime.json`, D2 option B). This story records
each during the Gate test step through `spindle_kpi::record` (`story:kpi-ratchet-check`) and adds
their values in `kpi/baseline/runtime.json`, from which `task check:kpi` holds the lane.

Lines are re-read at 49631a56b (`wave/49` closed), where `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are implemented.

## Why

The owner, 2026-11-29: "make sure we have kpis on our spec where it makes sense ... not only
runtime". Epic: "Runtime figures counted exactly on a fixed workload (rally's scenario and the
notes fixture)". `story:hot-paths-skip-unused-work` found 48 blocking log reads for 24 loans in
0.17.0; nothing today notices such a count rising again except one bound of 6.

## Domain relations

- figure → baseline entry, one per figure id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: every figure here is measured and checked in the Gate — inferable (inferred from
  `Taskfile.yml:91-96`; no ess/1 document declares it)

## Decisions

- D1 (replaces the second test binary of revision 1, plan critics round 1): the producer is a
  module `figures` of the existing integration-test binary of `spindle-host`
  (`crates/spindle-host/tests/spindle-host/main.rs`), so the crate keeps one test binary
  (the workspace rules § Tests stay fast). The binary gains a counting `#[global_allocator]` with
  thread-local counters, as `crates/spindle-telemetry/tests/blocking.rs:24-68` has: an increment of
  a thread-local per allocation, the cost of which the report names (the binary's time before and
  after). B: a program run by a task after the test step.
- D2: the notes workload is the commands the story writes into the producer, fixed in code, with
  identities and a clock set by it; the report lists them.
- D3: a host turn is one call of `Host::advance` (`host.rs:2390`) or `Host::submit` (`:2240`) that
  ran at least one command; `host_turns` counts them over the workload — inferred, a reading of the
  host API; the implementor names the counted calls in the report.
- D4: `envelopes` and `envelope_bytes` are counted on rally run with its three components in one
  process over the in-process channel (as `crates/spindle-cli/tests/spindle-cli/processes.rs:370`
  runs it): the envelopes the senders put on the channel and the bytes of their frames; for notes,
  one component, both are 0 and are not declared.
- D5: `allocations` counts the allocations of the measuring thread only, as `blocking.rs` does;
  any thread the host starts is named in the report, and the workload runs on one thread.
- D6 (default A): A, totals over the workload, with `commands` as a figure of its own, so a cost per
  command is `total / commands` and every value is an integer. B: one figure per command name.
- D7: `runtime.bulk_write.log_calls` is recorded by the existing unit test
  `a_bulk_write_reads_versions_in_one_batch` through `spindle_kpi::record`; its `assert!(all <= 6)`
  stays. `spindle-kpi` becomes a dev-dependency of `spindle-host` and `spindle-kernel`.
- D8: the values are exact, so they are taken in this story's own change with `task kpi:take` after
  the first run; no run of `main` is waited for.
- D9: the `figures` module also runs in the macOS lane (`spindle-host` is in its filter,
  `story:macos-lanes-within-budget`) and records files there that no macOS check reads (that job
  holds lane `ci` alone, `story:kpi-ratchet-check` D8).
- D10: the tests this story adds change `test.workspace.tests` when `story:kpi-test-figures` has
  landed; the later of the two takes the count into `kpi/baseline/test.json` (decision 15 of round
  1: the count stays exact).
- D11 (coordinator's decision after round 1, catalogue D2 option B): the figure ids, their
  catalogue entries and tolerance 0 are declared by `story:kpi-catalogue-specified`; this story
  touches no ESS source and no generated output. A figure id it finds it needs beyond those 13 is
  added to `ess/domains/kpi-runtime.yaml` and `ess/kpi/runtime.json` with a regeneration, and to
  the table of `scripts/kpi-catalogue.adversary-test.sh` (runtime lines 39-51), whose count check
  (`[ "$n" -eq 35 ]`, line 89) and per-lane enum comparison (lines 95-99) move with it; the report
  states it as a departure. The runtime lines' tolerances are exact `0` and this story seeds no
  band, so it edits no table line otherwise.

## Acceptance

The runtime figures of rally, notes and the bulk write are equal on every run, valued in the runtime baseline, and `task check:kpi` fails when one rises.

- `figures_are_the_same_on_two_runs`: the producer runs each workload twice in one process and
  the two sets of figures are equal; run under 60 s.
- `kpi/baseline/runtime.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_runtime.Figure`, its value taken with `task kpi:take`; `task check:kpi` holds the
  lane (no "not held" line for `runtime`).
- After `task check`, `target/kpi/measured/` holds one measurement of this commit per figure above,
  and `task check:kpi` passes on the tree.
- With a scratch change that adds one store write to one rally command, `task check:kpi` fails with
  `kpi: worse runtime.rally.store_rows`, shown in the report and not committed.
- The figures are equal on the workstation and on the Gate of the pull request (the Gate passes
  with the committed baseline).
- The time of the `spindle-host` test binary before and after the counting allocator is reported;
  no test in it runs over 60 s; the Gate test step stays within 120 s, and its `within:` time on the
  pull request is reported beside the 72.0 s median of 18 `main` runs.
- `cargo nextest run -p spindle-host` runs one test binary of `spindle-host`.

## Scope

Lines read at 49631a56b. Every line is **cited** or **inferred**.

- `crates/spindle-host/tests/spindle-host/main.rs` (the allocator, the module) and
  `crates/spindle-host/tests/spindle-host/figures.rs` (new) — inferred; reads `examples/rally/ess`
  and `crates/spindle-control/tests/fixtures/notes` — cited
- `crates/spindle-host/Cargo.toml` dev-dependencies `:34-43` (`spindle-kpi`, `spindle-channel` for
  D4 if not there), `crates/spindle-kernel/Cargo.toml` dev-dependencies, `Cargo.lock` — inferred
- `crates/spindle-kernel/src/sqlite.rs:3403-3421` (D7) — cited
- `kpi/baseline/runtime.json` (new) — cited
- `kpi/baseline/test.json` (D10) — inferred; `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched (D11): `ess/` and the generated projections — inferred
- Would collide with: `story:kpi-test-figures` and `story:kpi-build-figures` on
  `kpi/baseline/test.json` and `Cargo.lock`; `story:kpi-ratchet-check` on `Cargo.lock` (ordered
  before); changes to `host.rs` or the telemetry counters move the figures and take the baseline
  again — inferred

## Delivered

Wave 50, unit U3, merged into wave/50 at 5eba9f73c (unit 8408715b1 and a0f116754, adversary merge 6a9f293aa of f1548864c, round 2 52e0db409). Values taken into `kpi/baseline/runtime.json`: rally commands 87, store_rows 87, store_bytes 21752, host_turns 21, envelopes 66, envelope_bytes 18573, allocations 109581, store_calls 437; notes commands 12, store_rows 12, store_bytes 1291, host_turns 6, allocations 1477, store_calls 60; bulk_write.log_calls 3. The same values came out in 25 runs and in 24 separate processes with CI, timezone and locale variables changed. The adversary's red case: one more log read after every command moved none of the 13 figures on memory stores. Two `store_calls` figures, every `Store` call of the workload counted by a wrapper in the test, reads included, now hold it.

Changed from the plan, during the wave:

- Rally runs on memory stores, not the laptop environment's SQLite stores (D4/D5): on SQLite each log call runs on a tokio blocking thread started or reused by timing, and 25 runs gave 14 different allocation counts. On SQLite the six figures other than allocations equal the memory ones (adversary case). The SQLite cost is held by `bulk_write.log_calls`.
- `envelope_bytes` is computed by rebuilding each envelope as the in-process channel encodes it, checked against the senders' `binding.*.sent` counters; envelope figures count first sends, not redeliveries.
- Notes has two components and one binding; the catalogue declares no envelope figures for notes.
- Two figures beyond the thirteen (D11): `runtime.rally.store_calls` and `runtime.notes.store_calls`, declared in `ess/domains/kpi-runtime.yaml` and `ess/kpi/runtime.json` with the regeneration, and the catalogue adversary's table at 37 figures.
