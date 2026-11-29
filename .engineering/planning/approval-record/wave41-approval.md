---
format: aep.planning-md/3
id: approval-record:wave41-approval
kind: approval-record
status: accepted
title: Wave 41 runs the VM test budget and the admission durations
relations:
- decides: story:qemu-console-helper-built-once
- decides: story:qemu-network-isolation-case-fast
- decides: story:vm-tests-under-the-runner-budget
- decides: story:admission-durations
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T07:00:14Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 41 on 2026-11-29 under the host operator's standing rule,
given with D-W35 on 2026-11-28 ("wave scope from accepted epics with budget fixes first is yours to
decide; report it as decided"), and the operator's order that spindle keeps being developed with its
planned features. No story under an agreed epic is open; `epic:runtime-observability-depth` is
still draft, as in waves 38 to 40.

- Budget fixes first, one unit on one branch: `story:qemu-console-helper-built-once` and
  `story:qemu-network-isolation-case-fast` (both filed at wave 40's close), then
  `story:vm-tests-under-the-runner-budget` (drafted at wave 40's scoping).
- Then the next step of `epic:runtime-observability-depth`: `story:admission-durations`.
- Left out: `story:telemetry-frame-capacity` (its planned design, omitting empty histograms, does
  not shrink the all-filled frame; the design is open), `story:view-read-families` (a wire decision
  on `sum_us`, and the same `FAMILIES` lines as U2), `story:control-process-metrics`,
  `story:binding-external-timer-durations` (a wire change) and
  `story:egress-tests-steady-under-load` (stale). No story for the workspace test step: wave 40's
  gate ran it in 22.0 s of 120 s.

The coordinator reported this selection to the host operator as decided; it stays reversible on
the branch until the wave's PR merges.

## Critics

- Round 1, at 69266f3e0: `review-result:wave41-des-r1` approves; `wave41-acc-r1` (two blockers:
  the network-isolation bound and the hang demonstration), `wave41-par-r1` and `wave41-sco-r1` ask
  for revisions. Fixed in acd11bae6, which also took the frame story out of the wave.
- Round 2, at acd11bae6: `review-result:wave41-acc-r2` asks for one revision (a warning: a sum of
  waits per test). Fixed in 3f411d0f6 without another round.

## The wave

Page: `.engineering/waves/wave-41.md`. Integration branch `wave/41`, forked from wave 40's closed
branch at 21884c26e (PR 123).

- U1 `story:qemu-console-helper-built-once`, `story:qemu-network-isolation-case-fast`,
  `story:vm-tests-under-the-runner-budget`, in that order on one branch
- U2 `story:admission-durations`

Merge order: U2, then U1.

## Commits it covers

The unit commits, the merges into `wave/41`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.35.0 after the PR merges.
