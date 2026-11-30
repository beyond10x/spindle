---
format: aep.planning-md/3
id: review-result:wave51-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

Findings, one line each (`artifact — reason — citation`):

1. story:kpi-test-figures — the +2 shift was not applied to the exact-count lines: "Lines 52-53 (the exact counts, `0`)" must read 54-55 (the table holds `test.workspace.tests` at line 54 and `skipped` at line 55). — <local path> scripts/kpi-catalogue.adversary-test.sh:54-55
2. story:kpi-test-figures — the build lane's row is still given as "(line 57)", while the table holds `build.gate.test_build_ms` at line 59 (line 57 is `test.workspace.slowest_ms`). The same body says 74-75 and 62-64 for the other two lanes in the same sentence. — kpi-test-figures.md:94-95, scripts/kpi-catalogue.adversary-test.sh:57,59
3. story:kpi-test-figures — the scope line still reads "edit line 59, 72-73 and 60-62", while the docs rows are lines 74-75 and the ci rows lines 62-64. — kpi-test-figures.md:136, scripts/kpi-catalogue.adversary-test.sh:62-64,74-75
4. story:kpi-build-figures — "Line 56 above it is the test lane's" is a stale reference. The row directly above `build.gate.test_build_ms` (line 59) is line 58, and the test lane's lines are 56-58. — kpi-build-figures.md:74, scripts/kpi-catalogue.adversary-test.sh:56-59
5. story:kpi-docs-figures — "before `story:kpi-ci-job-figures` edits lines 60-62" must read 62-64; line 76 of the same body already says 62-64. — kpi-docs-figures.md:110-111, scripts/kpi-catalogue.adversary-test.sh:62-64
6. story:kpi-ci-job-figures — "this story edits lines 60-62 to the tolerances" must read 62-64; line 87 of the same body says 62-64. — kpi-ci-job-figures.md:87-88, scripts/kpi-catalogue.adversary-test.sh:62-64

The references that were updated match the tree at c9fd6c7ba:
- Count 37 at line 91.
- Enum comparison at lines 97-101.
- Table compare at line 104.
- Table at lines 39-75.
- Row groups: test 54-58, build 59-61, ci 62-64, artefact 65-73, docs 74-75.

Only the six lines above were left on the old numbers. They sit in sentences beside updated ones, so a reader of any of those four bodies meets two different line numbers for one row.

On p2, I found no defect in the shape. It is one story with one fixture that only its own tests read, so there is no read of state another item produces. I traced these reads:
- The fixture `omitted-parameter/` is created in p2's own scope (p2-decisions.md:30).
- `kpi/baseline/test.json` does not exist in the tree yet (the tree holds only `kpi/baseline/runtime.json`).
- `check:postgres` exists at Taskfile.yml:201.
- The cited flow-writer examples are present at view_field_filters.rs:452 and bench.yaml:180.

Round-1 findings 3 and 5 are closed:
- The order against `story:kpi-test-figures` is now stated (p2-scope.md:21-24). The count is `higher`, so a p2 that lands second only leaves the count to be taken again and does not break the gate. An edge is not needed.
- The fixture is named in D7 and is p2's own (p2-acceptance.md:7).

Files p2 shares with the four KPI stories:
- `CHANGELOG.md`: one line each under `[Unreleased]`.
- `kpi/baseline/test.json`: p2 takes nothing, and `story:kpi-test-figures` takes the count after the merges.
- `crates/spindle-host/tests/spindle-host/main.rs`: p2 adds a `mod` line. `story:kpi-runtime-figures` (wave 50) already added `figures` there, so it is merged and no longer concurrent.
- `website/docs/status.md` and `website/data/status.json`: no KPI story body names them.
- `Cargo.lock`: p2 adds no dependency.

What I read: 5 plan files for p2 (outcome, why, decisions, acceptance, scope), `des-r1.md`, the brief, and the 4 KPI bodies against their `.r4.md` copies. In the tree I read `scripts/kpi-catalogue.adversary-test.sh`, `Taskfile.yml`, `kpi/baseline`, the host test directory and the cited fixture lines. I did not run `aep plan artifact show`, `graph` or `validate`: no store was reachable (the CLI found no `.engineering/project.yaml`). I walked 0 edges and traced 0 acceptance reads to a producer through the store. The one acceptance read of produced state I could find (the fixture) is produced inside p2.

What I could not establish:
- I could not read the graph, so a cycle or a `depends_on` edge outside the set is unchecked.
- I did not check whether p2's change to `view.rs` and `host.rs` moves the exact `runtime.rally.allocations` figure in `kpi/baseline/runtime.json`, which `task check:kpi` (Taskfile.yml:46) holds. That depends on whether rally or notes evaluate filtered views, and on whether the new omitted-parameter listing allocates on the success path. The scope names no such file and the acceptance names no `check:kpi` run. This is out of my lane (scope and acceptance).
- I did not verify p2's other `view.rs`, `host.rs`, `answer.rs` and `status.rs` line citations. They belong to the scope critic.

```findings
- file: <local path>
  line: 93
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-test-figures still names the exact-count lines as 52-53; after the +2 shift they are lines 54-55 (test.workspace.tests, test.workspace.skipped)"
- file: <local path>
  line: 94
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-test-figures still names the build lane's row as line 57; build.gate.test_build_ms is line 59 (line 57 is test.workspace.slowest_ms)"
- file: <local path>
  line: 136
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-test-figures scope still reads 'line 59, 72-73 and 60-62'; the docs rows are lines 74-75 and the ci rows lines 62-64"
- file: <local path>
  line: 74
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-build-figures says 'Line 56 above it is the test lane's' but the row directly above build.gate.test_build_ms (line 59) is line 58 and the test lane's lines are 56-58"
- file: <local path>
  line: 111
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-docs-figures says story:kpi-ci-job-figures edits lines 60-62; the ci rows are lines 62-64 (as line 76 of the same body says)"
- file: <local path>
  line: 88
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-ci-job-figures says this story edits lines 60-62; the ci rows are lines 62-64 (as line 87 of the same body says)"
```
