---
format: aep.planning-md/3
id: review-result:wave51-par-r3
kind: review-result
status: active
title: Plan critic (parallel safety), round 3, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

All four of my round-2 findings are fixed, and the new runtime.json wording adds no collision.

- **KPI body line references:** The four references now match the 37-row table at c9fd6c7ba.
  - kpi-test-figures.md:93-95 and :136 now read 54-55 for the exact counts, 59 for the build row, 74-75 for docs and 62-64 for ci.
  - kpi-build-figures.md:74 reads "Line 58 above it".
  - kpi-docs-figures.md:110-111 and kpi-ci-job-figures.md:87-88 read 62-64.
  - A grep of the four bodies for the old ranges (60-62, 72-73, 52-53, 54-56) finds none.
- **`task check:conformance`:** p2-acceptance.md:28 now names it, and `Taskfile.yml:96` defines it.
- **`kpi/baseline/runtime.json`:** p2-acceptance.md:34-36 and p2-scope.md:28-29 say p2 writes it only if a runtime figure improves, through `kpi:take` (`Taskfile.yml:513`). The file is tracked in the tree. None of the four wave-51 KPI bodies names `runtime.json` or a runtime figure to write; the only hits for "runtime" are `story:kpi-runtime-figures` as a dependency, which is already merged. So there is no shared file. On p2's branch `check:kpi` does not hold the test lane, because that lane has no baseline file there.

What I read: p2-scope.md and p2-acceptance.md in full, the revised sections of the four KPI bodies, the table in `scripts/kpi-catalogue.adversary-test.sh`, and the `check:conformance`, `check:kpi` and `kpi:take` tasks in `Taskfile.yml`.

What I could not establish: nothing in p2 or the four KPI bodies. story:kpi-release-artefact-figures is outside the set but still cites "60-62" and "72-73" at <local path> That is the old numbering, and I did not judge it.

```findings
[]
```
