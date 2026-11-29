---
format: aep.planning-md/3
id: approval-record:wave38-approval
kind: approval-record
status: accepted
title: 'Wave 38 runs two stories: the refused-bound unknown-commit mark and the metric families route'
relations:
- decides: story:refused-bound-marks-an-unknown-commit
- decides: story:metric-families-route
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T00:52:56Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 38 on 2026-11-29 under the host operator's standing rule,
given with D-W35 on 2026-11-28 ("wave scope from accepted epics with budget fixes first is yours to
decide; report it as decided"), and the operator's order relayed the same day that spindle keeps
being developed with its planned features. No accepted story was left in the backlog.

- `story:refused-bound-marks-an-unknown-commit`: a correctness follow-up of wave 35, filed from its
  adversary's finding. A request record says a bound command's write did not land when the store
  reported its outcome unknown.
- `story:metric-families-route`: the next step of the observability chain wave 35 started
  (`epic:runtime-observability-depth`, still draft). It depends only on
  `story:observe-label-vocabulary`, delivered in release 0.30.0.

The coordinator reported this selection to the host operator as decided; it stays reversible on
the branch until the wave's PR merges.

## Critics

- Round 1, on `wave/38` at 8eed97f6: `review-result:wave38-des-r1`, `wave38-par-r1` and
  `wave38-sco-r1` approve both stories; `wave38-acc-r1` approves `story:metric-families-route` and
  asks for two revisions (warnings) of `story:refused-bound-marks-an-unknown-commit`.
- Both warnings are fixed in the commit that carries this record, without a second round: the
  coordinator took them as resolved, since each fix names the check the critic asked for.

## The wave

Page: `.engineering/waves/wave-38.md`. Integration branch `wave/38`, forked from `main` at 67d78cd3
(wave 37, PR 118).

- U1 `story:refused-bound-marks-an-unknown-commit`
- U2 `story:metric-families-route`

Built in parallel; merged U1, U2.

## Commits it covers

The unit commits, the merges into `wave/38`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.32.0 after the PR merges.
