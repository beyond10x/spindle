# Wave 42

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. All stories serve vision:spindle.

Integration branch `wave/42`, forked from wave 41's closed branch at da49d24f9 (PR 125). The
scopers read 104f6ce49 (wave 41's head before its close commit); every line number in the stories
is read there. Release 0.36.0 follows this wave: it changes the product.

## Selection

No story under an agreed epic is open: `epic:observe` and `epic:runtime-observability` have every
decomposed story implemented, and `epic:runtime-observability-depth` is still draft. As in waves 38
to 41, the coordinator picked the wave under the standing rule: test-budget and test-coverage gaps
first, then the next step of the observability chain.

- `story:firecracker-vm-cases-measured` (U2): filed at wave 41's close. No CI job runs a
  Firecracker VM case, and wave 41 cut their waits to 45 s without a host that runs them.
- `story:view-read-families` (U1): the next step of `epic:runtime-observability-depth` after
  `story:admission-durations` (wave 41). Its rows are now a counter, so it changes nothing on the
  wire; wave 41 had left it out because a rows histogram would have changed what `sum_us` means.

Left out:

- `story:control-process-metrics`: it edits `metrics.rs` `counted` and `KEPT_LABELS`, the
  `MetricLabel` text of `ess/domains/observe.yaml` and the generated observe files, as U1 does. Its
  body is revised in this wave's plan (its decisions D1-D7, an acceptance that can be met) so that
  it is ready for wave 43, after U1.
- `story:telemetry-frame-capacity`: its design is open (wave 41).
- `story:binding-external-timer-durations`: it adds a sending instant to `Envelope`, a wire change.
- `story:egress-tests-steady-under-load`: stale, as wave 40 found.

Each story was scoped by one `story-scoper`. Each story's `## Scope` holds its surface.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:view-read-families` | `crates/spindle-host/src/host.rs` (`:2398-2539`, `:1830-1843`), `crates/spindle-host/src/host/reader.rs` (`:357-401`), `crates/spindle-telemetry/src` (`catalogue.rs`, `counters.rs`, `port.rs`), `crates/spindle-ingress/src/observe/metrics.rs` (`FAMILIES`, `counted`, `KEPT_LABELS`), `ess/fixtures/observe/metrics/families.json`, `ess/domains/observe.yaml:593-598`, the generated observe projections, the host, telemetry, ingress and cli tests, the observe docs, `CHANGELOG.md` |
| U2 | `story:firecracker-vm-cases-measured` | `.github/workflows/ci.yml` (a new job), `Taskfile.yml` (a new task `vm:firecracker`), `AGENTS.md:125-131`, `crates/spindle-docs/src/status.rs` (regenerating `website/data/status.json` and `website/docs/status.md`), `website/docs/examples/rally.md:129`, a pin file and fetch script, `CHANGELOG.md` |

Both units start at once. The shared files:

- U1 and U2 share no source file.
- Both append to `CHANGELOG.md` under `[Unreleased]` (U1 under `### Added`, U2 under
  `### Changed`); the later merge keeps both sides.
- Only U1 changes the `spindle.observe` model or its generated projections.

Merge order: U1, then U2. U2's acceptance is partly shown by the PR's own run of its new job, which
runs on `wave/42`'s PR.
