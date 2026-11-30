---
format: aep.planning-md/3
id: review-result:wave53-u2-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
revision: 1
---
approve

**What I read:** 3 artifacts. I listed the parent's promises before reading the item, then read the drafted story, U1 and the related stories:
- `aep plan artifact show epic:kpi-ratchet` (the parent)
- the drafted body `<local path>`
- `aep plan artifact show story:kpi-ci-job-figures` (U1, its D12 and its acceptance)
- `aep plan artifact show story:kpi-docs-figures`
- `aep plan artifact show story:kpi-take-refuses-an-empty-measurement`
- `aep plan artifact graph` and `aep plan artifact relations`
- in the tree at 18336e24e: `jq` over `ess/kpi/*.json` and `kpi/baseline/*.json`, plus spot checks of `AGENTS.md:43` and `crates/spindle-kpi/src/baseline.rs:238-245`

**Promises:** 16 extracted, 16 traced.
- From the parent, 13: the 9 Outcome bullets and the 4 decisions D1-D4.
- From the operator's order, 2: fix the measure or the band; no rerun habit.
- From `<local path>` § Tests stay fast, 1: find the commit and report the two times.
- 5 of the 16 fall to this defect, and the story claims all 5:
  - the check fails beyond tolerance, and a wall-clock band is set from a spread of 20 runs: D3 and D4.
  - a wall-clock baseline is seeded in its own change: D4 fresh seeds.
  - fix the measure or the band: D2 and D3.
  - no rerun habit: the `AGENTS.md` row and the acceptance line "no re-run answers a `worse`".
  - bisect and the two times: D1, Why § 1.
- The other 11 are claimed by stories already in the graph (implemented or active).
- The tree holds exactly 9 figures of kind `sampled`, and D4 moves all 9 (7 through `reband`, 2 through a fresh seed). Nothing is narrowed silently.
- The draft names its two narrowings itself, so neither is a gap:
  - `improved-not-taken` stops firing for `test.workspace.slowest_ms` and `docs.build_ms` (D3, "Cost").
  - Test-step headroom is left out (Scope, "Not in this story").
- Nothing reaches beyond the parent: `reband`, the 20-run minimum, the `Spread` doc text, and the `AGENTS.md` line each trace to the epic's D2 or to the operator's order.

**What I could not establish:**
- Parent D2 promises a band from "the last 20 `main` runs", but `ci.docs.wall_ms` is seeded from re-runs of the pull request's own job (D4, D6). This deviation already existed: it comes from U1's D12, a coordinator's decision, and the draft names it. I did not count it as introduced.
- Out of my lane (parallel-safety): U1 is still being seeded on draft PR 149 while U2 rewrites the `ci.json` tolerance lines and the `ci.docs.wall_ms` seed (D6, "the unit that merges second rebases").
- Out of my lane (design): D5 makes `approval-record:wave53-approval` conditional on "if the wave's approval names it", and gives no fallback if it does not.

```findings
[]
```
