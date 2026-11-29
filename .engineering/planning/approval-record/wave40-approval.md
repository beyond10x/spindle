---
format: aep.planning-md/3
id: approval-record:wave40-approval
kind: approval-record
status: accepted
title: Wave 40 runs five test-budget stories and the request histogram's labels
relations:
- decides: story:feed-turn-wait-under-long-hold
- decides: story:vm-guest-binaries-built-by-check-vm
- decides: story:qemu-tcp-test-intermittent
- decides: story:kernel-single-backend-features-build
- decides: story:request-histogram-operation-labels
- decides: story:small-view-writer-test-within-lane-bound
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T04:50:14Z", actor: "human:operator", revision: 2}
---
## Words

The coordinator chose the scope of wave 40 on 2026-11-29 under the host operator's standing rule,
given with D-W35 on 2026-11-28 ("wave scope from accepted epics with budget fixes first is yours to
decide; report it as decided"), and the operator's order that spindle keeps being developed with its
planned features. No story under an agreed epic is open; `epic:runtime-observability-depth` is
still draft, as in waves 38 and 39.

- Budget fixes first: `story:feed-turn-wait-under-long-hold` (drafted from wave 39's U3),
  `story:vm-guest-binaries-built-by-check-vm`, `story:qemu-tcp-test-intermittent`,
  `story:kernel-single-backend-features-build` (a gate gap, drafted from wave 39's U3) and
  `story:small-view-writer-test-within-lane-bound` (drafted from the release 0.33.0 pull request,
  whose PostgreSQL job ran it 15.7 s against the lane's 15 s bound with 215 of 215 passed).
- Then the next step of `epic:runtime-observability-depth`:
  `story:request-histogram-operation-labels`.
- Left out: `story:admission-durations`, `story:telemetry-frame-capacity`,
  `story:view-read-families`, `story:egress-tests-steady-under-load` (stale, to be rewritten) and
  the new draft `story:vm-tests-under-the-runner-budget`.

The coordinator reported this selection to the host operator as decided; it stays reversible on
the branch until the wave's PR merges.

## Critics

- Round 1, at fbb72b910: `review-result:wave40-acc-r1` (two blockers on the small-view story),
  `wave40-des-r1`, `wave40-par-r1` and `wave40-sco-r1` ask for revisions. Fixed in 9047a7138,
  which added three `depends_on` edges (U1 after U4, U3 after U2, U6 after U1).
- Round 2, at 9047a7138: `review-result:wave40-par-r2` and `wave40-sco-r2` approve;
  `wave40-acc-r2` (one blocker, a race in a U1 test) and `wave40-des-r2` (one warning on the draft
  runner story) ask for revisions. Fixed in 8313cb717.
- Round 3, at 8313cb717: `review-result:wave40-acc-r3` approves.

## The wave

Page: `.engineering/waves/wave-40.md`. Integration branch `wave/40`, forked from `main` at e69db9eb
(release 0.33.0, PR 122).

- U1 `story:feed-turn-wait-under-long-hold`
- U2 `story:vm-guest-binaries-built-by-check-vm`
- U3 `story:qemu-tcp-test-intermittent` (cut after U2 merges)
- U4 `story:kernel-single-backend-features-build`
- U5 `story:request-histogram-operation-labels`
- U6 `story:small-view-writer-test-within-lane-bound` (cut after U1 merges)

Merge order: U4, U1, U2, U5, then U3 and U6.

## Commits it covers

The unit commits, the merges into `wave/40`, review fix commits, the closing store commit, one PR to
`main` through the bot, and release 0.34.0 after the PR merges.
