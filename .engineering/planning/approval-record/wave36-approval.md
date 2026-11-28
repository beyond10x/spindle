---
format: aep.planning-md/3
id: approval-record:wave36-approval
kind: approval-record
status: accepted
title: 'Wave 36 runs three stories: control test deadlines under the kill, toolchain install, the paused-leader answer'
relations:
- decides: story:control-test-deadlines-under-the-kill
- decides: story:toolchain-install
- decides: story:paused-leader-answer-steady
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 36 on 2026-11-28 under the host operator's standing rule,
given with D-W35 on the same day: "wave scope from accepted epics with budget fixes first is yours
to decide; report it as decided."

- `story:control-test-deadlines-under-the-kill` and `story:paused-leader-answer-steady` are
  test-budget fixes, taken by the coordinator under that rule. Each comes from a CI run that went
  red on 2026-11-28 and passed on a rerun the release waited on (run 46163083185 for 0.28.0, run
  46190502065 for 0.30.0).
- `story:toolchain-install` was accepted for wave 36 by the host operator on its own authority on
  2026-11-28 (D-W36-toolchain A), with the requesting consumer's answers D1 and D2.

## Critics

- Round 1, on `wave/36` ed41c67e: `review-result:wave36-acc-r1` needs-revision (all three stories),
  `wave36-des-r1` approve, `wave36-par-r1` needs-revision (`story:paused-leader-answer-steady`),
  `wave36-sco-r1` needs-revision (`story:toolchain-install`, `story:paused-leader-answer-steady`).
  Fixed in 22aacd1d.
- Round 2, on 22aacd1d: `review-result:wave36-par-r2` approve (all three),
  `wave36-sco-r2` approve for `story:control-test-deadlines-under-the-kill` and
  `story:paused-leader-answer-steady`, needs-revision (warnings) for `story:toolchain-install`,
  `wave36-acc-r2` approve for `story:paused-leader-answer-steady`, needs-revision (warnings) for the
  other two. The design critic was not run again: round 1 approved and no edge or owner changed.
- The round-2 findings were all warnings and their fixes add acceptance lines (D3, D4, D9 of
  `story:toolchain-install`, the asset named for an unsigned release) or make one line branch on an
  observable (the port-race test of `story:control-test-deadlines-under-the-kill`). They were fixed
  in the commit that carries this record, without a third critic round; the coordinator took them
  as resolved under the cap of three rounds.

## The wave

Page: `.engineering/waves/wave-36.md`. Integration branch `wave/36`, forked from `main` at 9a6bb69c
(release 0.30.0).

- U1 `story:control-test-deadlines-under-the-kill`
- U2 `story:toolchain-install`
- U3 `story:paused-leader-answer-steady`

Built in parallel; they share only `CHANGELOG.md`; merged U1, U3, U2.

## Commits it covers

The unit commits, the merges into `wave/36`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.31.0 after the PR merges.
