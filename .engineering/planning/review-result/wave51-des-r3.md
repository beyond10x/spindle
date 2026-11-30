---
format: aep.planning-md/3
id: review-result:wave51-des-r3
kind: review-result
status: active
title: Plan critic (design), round 3, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

All six line references now match the table in `scripts/kpi-catalogue.adversary-test.sh`. The runtime-figure gap is closed in p2.

- **Line references:**
  - `kpi-test-figures.md` has 54-55 at :93, 59 at :95, and 74-75 and 62-64 at :136.
  - `kpi-build-figures.md:74` reads "Line 58 above it".
  - `kpi-docs-figures.md:111` reads 62-64.
  - `kpi-ci-job-figures.md:88` reads 62-64.
  - A grep for the old numbers across the four bodies finds none left.
- **Runtime gap:**
  - `p2-acceptance.md` now ends with a `task check:kpi` bullet. It says no runtime figure may be worse, an improved one is taken with `task kpi:take LANES=runtime`, and a worse one is fixed rather than taken with `AUTHORIZED_BY`.
  - `p2-scope.md:28` lists `kpi/baseline/runtime.json`.
  - The vocabulary matches `Taskfile.yml:497-519`: the `LANES` default includes `runtime`, `kpi:take` takes a better value, and `AUTHORIZED_BY` is the only route for a worse one.

What I read: the six changed lines in the four KPI bodies, the tail of `p2-acceptance.md`, `p2-scope.md:28-29`, and `Taskfile.yml:497-526`.

What I could not establish: none new. The store graph was still unreachable, as in round 2.

```findings
[]
```
