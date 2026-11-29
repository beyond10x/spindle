---
format: aep.planning-md/3
id: story:kpi-runtime-figures
kind: story
status: draft
title: The runtime cost of two fixed workloads is counted exactly and held by the baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
revision: 1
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
`store.bytes_written` counters a `CountingStore` keeps, `crates/spindle-telemetry/src/kernel.rs:52-66`,
read through `Host::counters`, `crates/spindle-host/src/host.rs:2181`), `host_turns` (D3),
`envelopes` and `envelope_bytes` (D4), `allocations` (D5). One more figure,
`runtime.bulk_write.log_calls`: the blocking log calls of renewing 24 rows in one bulk write, today
held only as `assert!(all <= 6)` (`crates/spindle-kernel/src/sqlite.rs:3398-3418`).

Each figure is written into `target/kpi/measured/` during the Gate test step and held by
`task check:kpi` against `kpi/baseline.json`.

Lines are read at 0ee48e922 (`wave/47`).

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

- D1 (default A): A, the producer is a second integration-test binary of `spindle-host`,
  `crates/spindle-host/tests/figures.rs`, with a counting `#[global_allocator]` as
  `crates/spindle-telemetry/tests/blocking.rs:24-66` has; a global allocator needs a binary of its
  own, the one exception to one test binary per crate, as for `blocking.rs`. It runs in the Gate
  test step and writes `target/kpi/measured/runtime.json`. B: a program run by a task after the
  test step.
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
- D7: `runtime.bulk_write.log_calls` is written by the existing unit test
  `a_bulk_write_reads_versions_in_one_batch` into `target/kpi/measured/bulk-write.json`; its
  `assert!(all <= 6)` stays.

## Acceptance

The runtime figures of rally, notes and the bulk write are equal on every run, and `task check:kpi` fails when one rises.

- `figures_are_the_same_on_two_runs`: the producer runs each workload twice in one process and
  the two sets of figures are equal; run under 60 s.
- After `task check`, `target/kpi/measured/runtime.json` and `bulk-write.json` validate against
  `spindle.kpi.KpiMeasurements` and hold every figure above; `kpi/baseline.json` holds each, kind
  `exact`, tolerance 0, job `gate`, its value taken with `task kpi:take`.
- `task check:kpi` passes on the tree; with a scratch change that adds one store write to one rally
  command it fails with `kpi: worse runtime.rally.store_rows`, shown in the report and not
  committed.
- The figures are equal on the workstation and on the Gate of the pull request (the Gate passes
  with the committed baseline).
- The time of the new test binary is reported; no test in it runs over 60 s; the Gate test step
  stays within 120 s, and its `within:` time on the pull request is reported beside the 72.0 s
  median of 18 `main` runs.
- `cargo nextest run -p spindle-host` runs both binaries; `readelf -S` of the new binary shows no
  `.debug_*` section on the workstation.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `crates/spindle-host/tests/figures.rs` (new) — inferred; reads `examples/rally/ess` and
  `crates/spindle-control/tests/fixtures/notes` — cited
- `crates/spindle-host/Cargo.toml` dev-dependencies `:34-42` (`spindle-channel` for D4 if not
  there) — inferred
- `crates/spindle-kernel/src/sqlite.rs:3398-3418` (D7) — cited
- `kpi/baseline.json`: the runtime figures — cited
- `CHANGELOG.md` — inferred
- Would collide with: every lane story on `kpi/baseline.json`; changes to `host.rs` or the
  telemetry counters move the figures and take the baseline again — inferred

