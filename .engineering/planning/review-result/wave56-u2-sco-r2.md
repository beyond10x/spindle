---
format: aep.planning-md/3
id: review-result:wave56-u2-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
approve

Round 2 resolves both round-1 findings.

- **Baseline gap closed.** `kpi/baseline/test.json` is now in Scope (body line 326, "KPI"). An acceptance line (body lines 274-277) takes `test.workspace.tests` as the base's count plus 3 with `task kpi:take`. The three tests are the two new `spindle-kernel` cases and the one `spindle-cli` refusal case. It also says `test.workspace.skipped` does not change and that `task check:kpi` passes. This is the epic promise at `.engineering/planning/epic/kpi-ratchet.md:31`. The collision with U1's count moving 2831 to 2846 is named and given a rule (body lines 347-351).
- **Epic tie added.** Why § (body lines 32-38) cites `kpi-ratchet.md:75` (D3) and `:41-42` (test figures). It says the PostgreSQL job holds no slowest-test figure, and that `test.postgres.run_ms` (baseline 69853 ms, band 35 %) stays inside its band. The cited lines in `kpi/baseline/test.json` and `ess/kpi/test.json` match the tree. An acceptance line holds `check:kpi JOB=postgres LANES=test` on CI (body line 281).

**Coverage.** I extracted 10 promises from the parent and traced 2 of them to this story: the test figures (the PostgreSQL run's time and the slowest test) and D3, budget defects first. The other 8 belong to stories already in the graph.

- **Narrowing is recorded.** Dropping the foreign-table-lock case narrows the earlier outcome, but D4 and "Not in this story" (body lines 227-231 and 364) state the drop and why. The epic does not ask for that case, so it is not a silent narrowing.
- **No reach beyond the parent.** The range check in `PostgresStore::open` and its two kernel tests follow from D2 A. The epic's exclusions name nothing here.
- **No double claim.** No other story in the graph claims the PostgreSQL lane's per-test bound.

Note, not a finding. "The base's count plus 3" at body line 275 could be read against U1's 2846 or this tree's 2831. The coordinator's merge rule at lines 347-351 settles it, so it needs no change from me.

Out of my lane: the checkability of the 7.5 s target, the D1 to D6 design, and the merge order of `CHANGELOG.md` and the baseline line with U1.

```findings
[]
```
