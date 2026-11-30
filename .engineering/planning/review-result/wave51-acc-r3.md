---
format: aep.planning-md/3
id: review-result:wave51-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

All seven round-2 findings are fixed, and the two new bullets add no finding.

- **Conformance bullet:** `p2-acceptance.md:28` now names `task check:conformance`, which is a task in the tree (Taskfile.yml:96).
- **KPI body line references:** they match the table in `scripts/kpi-catalogue.adversary-test.sh`.
  - Test exact counts are 54-55 and the build row is 59.
  - Docs rows are 74-75 and ci rows are 62-64.
  - The test lane's last row is line 58.
- **Where each was fixed:** `kpi-test-figures.md:93,95,136`, `kpi-build-figures.md:74`, `kpi-docs-figures.md:111` and `kpi-ci-job-figures.md:88`.
- **New KPI bullet:** `p2-acceptance.md:34-36` is checkable by the exit status of `task check:kpi` (Taskfile.yml:497).
  - It names `task kpi:take LANES=runtime` and `AUTHORIZED_BY`, both of which `kpi:take` accepts (Taskfile.yml:513-519).
  - `kpi/baseline/runtime.json` exists in the tree.
  - The scope line at `p2-scope.md:28-29` matches that bullet.

What I read: the 5 plan files of p2, with `p2-acceptance.md:25-36` and `p2-scope.md:18-29` re-read in full, and the five KPI story bodies at the cited lines. I checked the tree with `grep` and `sed` on the catalogue script, Taskfile.yml and `kpi/baseline`.

What I could not establish:
- I did not run `task check:kpi`, so I did not confirm that the 15 runtime figures of the coordinator's note are the ones it holds.
- I did not read `Predicate::to_node` in ESS, so the exact `defined(param.session_id)` literal is still unconfirmed.
- Out of my lane, not weighed: `kpi-release-artefact-figures.md` keeps the old row numbers, but it is outside the set.

```findings
[]
```
