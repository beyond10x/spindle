---
format: aep.planning-md/3
id: review-result:wave51-sco-r3
kind: review-result
status: active
title: Plan critic (scope), round 3, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

The six line-reference findings are fixed. I re-read each one against the tree at c9fd6c7ba (`scripts/kpi-catalogue.adversary-test.sh`).

- **kpi-test-figures.md:93** reads `54-55` (tests and skipped, lines 54-55 in the table).
- **kpi-test-figures.md:95** reads `59` for `build.gate.test_build_ms`.
- **kpi-test-figures.md:136** reads `74-75` and `62-64`.
- **kpi-build-figures.md:74** reads "Line 58 above it", and line 58 is the last test-lane row.
- **kpi-docs-figures.md:111** reads `62-64`.
- **kpi-ci-job-figures.md:88** reads `62-64`.

A grep of the four bodies finds no remaining `52-53`, `72-73`, `60-62`, `58-59` or "line 57".

The two additions to p2 are not reach beyond the parent.

- **Last bullet of p2-acceptance.md (`task check:kpi` holds the runtime figures):** `task check` already runs `check:kpi` (Taskfile.yml:46). Its default lanes are `runtime,test,build`, and `kpi:take` accepts `LANES=runtime` (Taskfile.yml:497-519). So the bullet restates the standing gate for this change and adds no new duty.
- **Last bullet of p2-scope.md (`kpi/baseline/runtime.json`):** the file exists at HEAD, and the bullet says it is read and written only if a figure moves. None of the four wave 51 KPI stories edits it. The only shared files remain `CHANGELOG.md` and `kpi/baseline/test.json`.
- **`task check:conformance`:** this name in the acceptance exists at Taskfile.yml:96.

**What I read:** the five line sites in the four KPI bodies and a grep of those four bodies for stale numbers. I also read the new bullets in p2-acceptance.md and p2-scope.md, and `kpi/baseline/`, the `check:kpi` and `kpi:take` definitions and `check:conformance` in the tree's `Taskfile.yml`.

**What I could not establish:** whether a p2 change moves a runtime figure. That is for the implementor's `check:kpi` run, not a plan question.

```findings
[]
```
