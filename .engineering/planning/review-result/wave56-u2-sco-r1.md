---
format: aep.planning-md/3
id: review-result:wave56-u2-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
needs-revision

**Findings**

1. story:postgres-lane-lease-case-headroom — the epic promises "an improvement not taken into the baseline in the same change" fails `check:kpi` (`.engineering/planning/epic/kpi-ratchet.md:31`). The story adds two tests that run in the workspace test step: `spindle-kernel` `postgres::the_store_transaction_bound_defaults_to_ten_seconds` and `spindle-cli` `postgres::a_malformed_transaction_timeout_setting_is_refused_before_connecting`. Neither is ignored, since both reach no database (body lines 180-190). `test.workspace.tests` is exact, `better: higher`, tolerance `absolute: 0` (`ess/kpi/test.json:4-12`), and its baseline is 2831 (`kpi/baseline/test.json:3-5`). +2 is `improved-not-taken` (`crates/spindle-kpi/src/rules.rs:301-306`). Exact figures are compared locally, so the story's own acceptance "`task check` passes locally" (body line 213) fails until the baseline is taken. Neither `kpi/baseline/test.json` nor `task kpi:take` appears in Scope (body lines 215-251) or Acceptance. The sibling `story:test-step-headroom` lists `kpi/baseline/test.json`. Add it to Scope, and add an acceptance line that the baseline holds the new count. U1 also adds tests (a new `split_view.rs` module and adversary cases), so both units move this one line of `kpi/baseline/test.json`. How the two merge is for the parallel-safety critic.
   - Evidence: `.engineering/planning/story/postgres-lane-lease-case-headroom.md:213` and `:215-251`.

2. story:postgres-lane-lease-case-headroom — the story names no sentence of the epic it serves, so its reach is only traceable by precedent. The epic's test figures are "the slowest test, the PostgreSQL run's time" (`kpi-ratchet.md:41-42`), and D3 puts "budget defects found by the measurement" first (`:75`).
   - The slowest-test figure, `test.workspace.slowest_ms`, belongs to the Gate job (`ess/kpi/test.json:35-43`), and the PostgreSQL job has no slowest-test figure. The story's outcome, the lane's slowest test under 15 s, is therefore held by no figure of the epic.
   - The defect was found by the per-test check on CI, not by a KPI measurement.
   - `test.postgres.run_ms` (band 35 %, baseline 69853 ms) will not move past its band, so no baseline change follows from it. The story should still say so.
   - This is not a blocker. `story:test-step-headroom` took the same `decomposes epic:kpi-ratchet` edge. Add one sentence in Why tying the story to `kpi-ratchet.md:41-42` and `:75`, or to the workspace rule.
   - Evidence: `.engineering/planning/story/postgres-lane-lease-case-headroom.md:1-25`.

**Part 3: coverage count**

I extracted 9 promises from the parent. They are the declaration of the figures, `spindle-kpi` and the check, the exact runtime figures, the test figures, the build figures, the CI figures, the artefact figures, the docs figures, and the baseline seeded in the change that adds a figure. Plus the D3 rule that budget defects come first.

The set is one story. It claims a part of the test-figures promise and D3 only through the workspace rule. The other promises are covered by other stories already in the graph and are out of this set. I traced 2 of 10 to this story. No other promise is claimed twice. The story narrows nothing silently: its "Not in this story" list names the state move's 5 s waits and the other lane tests.

**Out of my lane**

The following are for other critics. They did not set my verdict.
- Whether the 7.5 s and 6.334 s acceptances are checkable.
- The D1 to D5 design (the setting in `Database`, the 1 to 10 range).
- The shared edits to `CHANGELOG.md` and `kpi/baseline/test.json` with U1.

```findings
[
  {
    "file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md",
    "line": 215,
    "category": "scope",
    "severity": "blocker",
    "verdict": "needs-revision",
    "origin": "introduced",
    "message": "Epic promises an improvement not taken into the baseline in the same change fails check:kpi (.engineering/planning/epic/kpi-ratchet.md:31). The story adds two non-ignored tests (acceptance lines 180-190), which raises exact figure test.workspace.tests (higher is better, tolerance 0, ess/kpi/test.json:4-12, baseline 2831 at kpi/baseline/test.json:3-5) and fails with improved-not-taken (crates/spindle-kpi/src/rules.rs:301-306). Scope does not list kpi/baseline/test.json or task kpi:take, and acceptance 'task check passes locally' (line 213) cannot hold. Add the file to Scope and an acceptance line for the new count, as story:test-step-headroom did."
  },
  {
    "file": ".engineering/planning/story/postgres-lane-lease-case-headroom.md",
    "line": 24,
    "category": "scope",
    "severity": "note",
    "verdict": "approve",
    "origin": "introduced",
    "message": "The story decomposes epic:kpi-ratchet but its Why cites only the workspace rule, not an epic sentence. The epic's test figures (.engineering/planning/epic/kpi-ratchet.md:41-42) have no PostgreSQL slowest-test figure, and D3 (:75) speaks of defects found by the measurement, while this one was found by the per-test check on CI. Add one sentence tying the story to those lines and stating that test.postgres.run_ms stays inside its 35 % band, so no baseline change follows from it."
  }
]
```
