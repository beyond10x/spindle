---
format: aep.planning-md/3
id: review-result:wave56-u2-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
approve

Round 2 body re-read in full. The round-1 collision is now stated: `kpi/baseline/test.json`, the `test.workspace.tests` line, is named in Scope (`:KPI` entry) and in the collision list with U1. Both name the coordinator's rule: each unit takes its own count with `task kpi:take`, and the coordinator takes the count once on the integration commit after both merge. The acceptance carries the count too: "the base's count plus 3", with `task check:kpi` passing on the unit's commit. The three new non-ignored tests match the entries listed: two in `spindle-kernel`, one in `spindle-cli`. That is the one pair that collided, and the plan now says so.

Rest of the set against U1 (unit/w56-views, commit 45adb45ceb):
- **CHANGELOG.md:** both edit `## [Unreleased]`, and the body names it as adjacent lines resolved by whichever merges second.
- **`crates/spindle-cli/tests/spindle-cli/`:** U1 edits `main.rs` (one `mod split_view;` line), `front.rs` and adds `split_view.rs`. U2 edits `postgres.rs` and `postgres/replicas.rs` and adds no module.
- **`adversary_w31_u6.rs`:** dropped from the edits and listed read-only, with a guard against any diff to it.
- **New read-only surfaces:** `egress.rs`, `state.rs` and `state_move.rs` are untouched by U1.
- **Product code:** the kernel's `postgres.rs` and `crates/spindle-cli/src/database.rs` are not in U1's file list or diff.
- **Database server:** U1's new tests never touch PostgreSQL, so they cannot skew U2's lane timings.

Counts for the set (U2 against U1):
- **Surfaces:** 1 item placed by cited surface (one test file placement is marked inferred in the body, and it is not a surface shared with U1), 0 inferred, 0 unplaced.
- **Acceptance reads:** 1 traced to a producer in the set, the KPI baseline written by U1's unit. 0 are recorded by a `depends_on` edge. The shared line is covered by the coordinator's merge rule, which the body states.

What I could not establish:
- Whether U1's own body states the same KPI rule. That belongs to U1's set, not this one.
- Whether the adversary rounds on both units will each add a `mod` line to `tests/spindle-cli/main.rs`. That is outside the stories as drafted.
- Anything in the design, scope or acceptance lanes, for example whether the 7.5 s target is checkable. I did not weigh those, and they did not set this verdict.

```findings
[]
```
