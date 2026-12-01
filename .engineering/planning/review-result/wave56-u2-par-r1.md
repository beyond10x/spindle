---
format: aep.planning-md/3
id: review-result:wave56-u2-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
needs-revision

postgres-lane-lease-case-headroom — an unnamed collision with story:cross-component-view-refused (U1) on `kpi/baseline/test.json`, the `test.workspace.tests` line (cited). The body's collision list (`:252-263`) names CHANGELOG, the test directory and the fixture, but not this file. `ess/kpi/test.json:5-14` makes `test.workspace.tests` an exact figure with tolerance `absolute: 0`, and `crates/spindle-kpi/src/rules.rs:23-26` makes any improvement an `ImprovedNotTaken` failure of `check:kpi`. `task check` runs `check:kpi` after the test step (`Taskfile.yml:47`), and U2's acceptance requires `task check` to pass (`:213`). The story adds two non-ignored cases (`:180-190`), so its tree must take a new count into that baseline. U1 has already rewritten the same line, 2831 to 2846, in commit 45adb45ceb on unit/w56-views (U1's tree). The count is also order-dependent. U2 alone gives 2833, U1 alone 2846, and both together 2848. Whichever unit merges second hits a line conflict and must re-measure. The body's Scope lists no `kpi/baseline/test.json`. The Guard list (`:206-209`) does not exclude it either. Remedies, without choosing: an ordering edge between the two stories that records `kpi/baseline/test.json` as its reason, or taking the count once after both merge, with neither unit editing the file. Either way the body should name the file and the `kpi:take` step.

Other pairs I checked, and found stated correctly or not colliding:
- **CHANGELOG.md:** both edit `## [Unreleased]`. The body names it (`:257-258`), so it is acknowledged.
- **tests/spindle-cli:** U1 edits `main.rs` (one `mod split_view;` line), `front.rs` and adds `split_view.rs`. U2 edits `postgres.rs`, `postgres/replicas.rs` and `adversary_w31_u6.rs`. There is no shared file, and the body's claim at `:259-261` holds.
- **Product code:** U2's `spindle-kernel/src/postgres.rs` and `spindle-cli/src/database.rs` are untouched by U1.
- **Struct literals:** no struct literal of `Database` exists outside `postgres.rs`, so the new field breaks no file U1 edits.
- **Docs:** U1 edits `AGENTS.md`, `docs/design/spindle.md` and `specification.md`. U2 edits `environment-and-admission.md`. No overlap.
- **Shared database server:** U1's new tests never touch PostgreSQL, so they cannot skew U2's lane timings, which matter given the server-wide xmin effect in the body's § 2.

What I read: 1 story body and its parts (draft only; the artifact is not in the store), the U1 plan body and the U1 commit diff (22 files) on unit/w56-views, `Taskfile.yml`, `ess/kpi/test.json`, `kpi/baseline/test.json`, `crates/spindle-kpi/src/rules.rs`, and the `Database` sites by `git grep`.

Counts for the set (U2 against U1):
- **Surfaces:** 1 item placed by cited surface, 0 inferred, 0 unplaced.
- **Acceptance reads:** 1 traced to a producer in the set (the KPI baseline, produced by U1's edit). 0 are recorded by a `depends_on` edge, since there is none.

What I could not establish:
- Whether the adversary rounds on both units will each add a `mod` line to `tests/spindle-cli/main.rs`. That is outside the stories as drafted, so it is not a finding.
- Whether U2 should add a decision row to `docs/design/spindle.md`, which U1 also edits. That is the design and scope critics' lane, and it sets no verdict here.

```findings
- file: .engineering/planning/story/postgres-lane-lease-case-headroom.md
  line: 213
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the story adds two non-ignored tests and requires `task check` to pass, so it must take a new test.workspace.tests count into kpi/baseline/test.json (exact figure, tolerance absolute 0, ess/kpi/test.json:5-14; rules.rs:23-26 fails any improvement not taken). Story U1, story:cross-component-view-refused, rewrites the same line in commit 45adb45ceb (2831 to 2846). Both land on kpi/baseline/test.json (cited), the final count depends on merge order, and neither the Scope nor the collision list (:252-263) names the file. Remedies: an ordering edge recording the file as its reason, or one post-merge take with neither unit editing it."
```
