---
format: aep.planning-md/3
id: approval-record:wave39-approval
kind: approval-record
status: accepted
title: Wave 39 runs four test-budget stories and the store and decision durations
relations:
- decides: story:process-tests-hold-their-ports
- decides: story:stdin-sigterm-cleanup-steady
- decides: story:feed-wait-under-load
- decides: story:store-and-kernel-durations
- decides: story:readiness-test-steady-under-load
revision: 4
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T02:20:33Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 39 on 2026-11-29 under the host operator's standing rule,
given with D-W35 on 2026-11-28 ("wave scope from accepted epics with budget fixes first is yours to
decide; report it as decided"), and the operator's order that spindle keeps being developed with its
planned features. No accepted story was left in the backlog.

- Budget fixes first: `story:process-tests-hold-their-ports`, `story:stdin-sigterm-cleanup-steady`
  and `story:feed-wait-under-load`, three tests that fail on a loaded host or a loaded PostgreSQL
  lane; `story:readiness-test-steady-under-load`, whose fix (ceb90c3e4) is already on `main` and is
  closed with one run of its tests.
- Then the next step of `epic:runtime-observability-depth`: `story:store-and-kernel-durations`,
  narrowed to the store and decision timing. Its request-histogram part moved to the draft
  `story:request-histogram-operation-labels` and its admission part to the draft
  `story:admission-durations`; neither is in this wave.
- `story:egress-tests-steady-under-load` stays draft: the 10 s lane wait it names is gone.

The coordinator reported this selection to the host operator as decided; it stays reversible on
the branch until the wave's PR merges.

## Critics

- Round 1, on `plan/39` at 5835bed12 (on `main` after the rebase: 72e3e6f02): `review-result:wave39-par-r1` approves all five;
  `wave39-acc-r1` (one blocker, warnings), `wave39-des-r1` and `wave39-sco-r1` ask for revisions.
  Fixed in 52bf1b526 (rebased: 472d0a5bb), which also split `story:admission-durations` out.
- Round 2, at 52bf1b526 (rebased: 472d0a5bb): `review-result:wave39-des-r2` approves all; `wave39-acc-r2` and
  `wave39-sco-r2` leave three warnings, fixed in 8c445c820, the commit before this record, without a third
  round: each fix names the line or test the critic asked for.

## The wave

Page: `.engineering/waves/wave-39.md`. Integration branch `wave/39`, forked from `main` at 1d1e6606
(release 0.32.0, PR 120).

- U1 `story:process-tests-hold-their-ports`
- U2 `story:stdin-sigterm-cleanup-steady`
- U3 `story:feed-wait-under-load`
- U4 `story:store-and-kernel-durations`
- U5 `story:readiness-test-steady-under-load` (close-out, no code)

Built in parallel; merged U1, U2, U3, U4.

## Commits it covers

The unit commits, the merges into `wave/39`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.33.0 after the PR merges.
