---
format: aep.planning-md/3
id: approval-record:wave42-approval
kind: approval-record
status: accepted
title: Wave 42 counts view reads and runs the Firecracker VM cases in CI
relations:
- decides: story:view-read-families
- decides: story:firecracker-vm-cases-measured
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T08:20:29Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 42 on 2026-11-29 under the host operator's standing rule,
given with D-W35 on 2026-11-28 ("wave scope from accepted epics with budget fixes first is yours to
decide; report it as decided"), and the operator's order that spindle keeps being developed with its
planned features. No story under an agreed epic is open; `epic:runtime-observability-depth` is
still draft, as in waves 38 to 41.

- `story:view-read-families`, the next step of `epic:runtime-observability-depth`: reads, read
  duration and rows returned per view. The rows are a counter, so nothing on the wire changes.
- `story:firecracker-vm-cases-measured`, filed at wave 41's close: a CI job, not a required check,
  runs `task check:vm` with a pinned Firecracker and kernel, so the 45 s Firecracker waits are
  measured.
- Left out: `story:control-process-metrics` (revised and ready; it shares `counted`, `KEPT_LABELS`
  and `observe.yaml` with `view-read-families` and depends on it, for wave 43),
  `story:telemetry-frame-capacity` (design open), `story:binding-external-timer-durations` (a wire
  change) and `story:egress-tests-steady-under-load` (stale).

The coordinator reported this selection to the host operator as decided; it stays reversible on
the branch until the wave's PR merges.

## Critics

- Round 1, at 0bf1cc77a: `review-result:wave42-sco-r1` and `wave42-par-r1` approve;
  `wave42-acc-r1` (two blockers: a refused read not shown timed, and a Firecracker acceptance that
  could not fail) and `wave42-des-r1` (one blocker: `check:vm` must set the Firecracker paths
  itself) ask for revisions. Fixed in 2d725f57c.
- Round 2, at 2d725f57c: `review-result:wave42-des-r2` approves; `wave42-acc-r2` asks for one
  revision (the status page is generated from `status.rs`). Fixed in 74d441a2e without another
  round.

## The wave

Page: `.engineering/waves/wave-42.md`. Integration branch `wave/42`, forked from wave 41's closed
branch at da49d24f9 (PR 125).

- U1 `story:view-read-families`
- U2 `story:firecracker-vm-cases-measured`

Merge order: U1, then U2.

## Commits it covers

The unit commits, the merges into `wave/42`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.36.0 after the PR merges.
