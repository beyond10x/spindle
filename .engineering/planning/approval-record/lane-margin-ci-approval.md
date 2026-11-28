---
format: aep.planning-md/3
id: approval-record:lane-margin-ci-approval
kind: approval-record
status: accepted
title: The PostgreSQL lane margin runs beside wave 35 on eventlog pinned by rev
relations:
- decides: story:postgres-lane-margin-ci
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-28T19:11:56Z", actor: "human:operator", revision: 2}
---
## Words

The host operator, acting with the operator's authority, 2026-11-28: "wave scope from accepted epics
with budget fixes first is yours to decide; report it as decided." `story:postgres-lane-margin-ci` is
a test-budget fix: the PostgreSQL lane ran 89.8 s (PR 109) and 98.5 s (PR 108) of its 100 s bound on
CI. The coordinator runs it beside wave 35, from `main`, as its own pull request.

On the eventlog release the host operator decided, 2026-11-28: "B now. Pin eventlog by rev
c3a8db5d and send the spindle PR green line as usual."

Its Acceptance follows the operator's D-LM = A of 2026-11-28 (cut the test cost, a 15 s per-test
check; no shards); PR 109 delivered the check and eleven cheaper tests. The `## Waits on` section now
records the pin. The change is a dependency pin and adds no test.

## Commits it covers

The pin of eventlog in `crates/spindle-kernel/Cargo.toml` and `Cargo.lock`, the CHANGELOG bullet,
this record and the story's moves, and one pull request to `main` through the bot.
