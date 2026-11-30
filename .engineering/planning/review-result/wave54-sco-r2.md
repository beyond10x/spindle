---
format: aep.planning-md/3
id: review-result:wave54-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:kpi-take-refuses-an-empty-measurement
- reviews: story:committed-events-survive-restart
revision: 1
---
approve

Round-1 finding resolved. `test-step-headroom.md` now says what it serves in its Why section (lines 24-37) and frames the story as a budget defect of `epic:kpi-ratchet`. It cites three things, and I checked each against the tree:
- The epic's "Test figures … the test step's time, the slowest test" sentence, at `.engineering/planning/epic/kpi-ratchet.md:41-42`.
- The workspace rule "Tests stay fast".
- The operator's "a gate that fails on runner spread is a defect", at `.engineering/planning/story/kpi-sampled-band-holds-runner-spread.md:131`.

The revision also narrowed the story. It now cuts 15 of the 16 slow tests, not all 16, and adds no `run` flag. The excluded console case is named and costs 0.3 to 0.7 s, so the narrowing is recorded (lines 10, 82, 157, 235, 297, 338). No promise is dropped silently.

The revised `committed-events-survive-restart.md` adds only timing plans and a merge-order note. The new `state_is_taken_with_component` case still sits inside the story's own `--state` outcome. No reach beyond the epic and no double claim appeared.

**What you read**
- The revised `test-step-headroom.md` in full, and the diff of both revised stories against their `.r1.md` copies.
- The two cited parent lines in the wave-53 tree, and `--link-within` in `crates/spindle-cli/src/cli.rs` at 33363af34 (it exists).
- Round 1's reading of the parents and the unchanged `kpi-take-refuses-an-empty-measurement.md`.

**What I could not establish**
- Out of my lane:
  - `committed-events-survive-restart.md` (wave-54 collisions, `cli.rs` bullet) still says headroom's "new body-read option may join" the `RunComponent` conflicts list. `test-step-headroom.md` D2 now says no `run` flag is added, so that hedge is stale. It belongs to parallel-safety or design.
  - Whether a `settle_within` setting must be declared in `ess/` first is marked inferred in the headroom story.
- The earlier unestablished point stands. No story asserts that a PostgreSQL-bound `run --component` process answers its rows after a restart. It is not a finding.

```findings
[]
```
