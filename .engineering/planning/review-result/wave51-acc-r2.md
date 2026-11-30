---
format: aep.planning-md/3
id: review-result:wave51-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

- story:view-filter-on-an-omitted-parameter — the conformance bullet names `task conform`, which is not a task in the tree, so a closer cannot run it. The task is `check:conformance`, whose run passes `--counts conformance.toml`. — <local path> (Taskfile.yml:96-101; `grep -n conform Taskfile.yml` finds `check:conformance` only)
- story:kpi-test-figures — "Lines 52-53 (the exact counts, `0`) do not change" is stale. In the tree the exact counts of the test lane are lines 54-55 of the table, and lines 52-53 are runtime rows. — <local path> (scripts/kpi-catalogue.adversary-test.sh:54-55)
- story:kpi-test-figures — the order sentence still names "`story:kpi-build-figures` (line 57)". The build figure is line 59 of the table. — <local path> (scripts/kpi-catalogue.adversary-test.sh:59)
- story:kpi-test-figures — the scope line says "the build, docs and ci-job stories edit line 59, 72-73 and 60-62". The docs rows are 74-75 and the ci rows 62-64; only 59 was moved. — <local path> (scripts/kpi-catalogue.adversary-test.sh:62-64, 74-75)
- story:kpi-build-figures — "Line 56 above it is the test lane's" is stale. The test lane's last row is line 58, directly above the build row at line 59. Line 56 is only its first sampled row. — <local path> (scripts/kpi-catalogue.adversary-test.sh:56-59)
- story:kpi-docs-figures — "`story:kpi-ci-job-figures` edits lines 60-62" is stale. The ci rows are 62-64, and the same body says "lines 62-64" at :76. — <local path> (scripts/kpi-catalogue.adversary-test.sh:62-64)
- story:kpi-ci-job-figures — "this story edits lines 60-62 to the tolerances" is stale. The ci rows are 62-64, and the same body says "(lines 62-64)" in the line above. Lines 60-61 are build's exact counts. — <local path> (scripts/kpi-catalogue.adversary-test.sh:60-64)

Round 1 against p2:
- Fixed: all four findings. The detail literals now match what the writer prints (view_field_filters.rs:452, bench.yaml:180). The no-501 bullet is limited to the four views of the D7 fixture. D5's second case has its own bullet at p2-acceptance.md:20-22. The PostgreSQL cases must have run and passed in `check:postgres`, which is Taskfile.yml:201.
- Fixed, checked against the tree: the count at line 91 (37), the enum comparison at 97-101, the table compare at 104, the table at 39-75, and the row groups test 54-58, build 59-61, ci 62-64, artefact 65-73, docs 74-75 all match.
- Remaining: only the stale references above, in the KPI bodies.

What I read: 5 plan files of p2 (outcome, why, decisions, acceptance, scope) with `cat -n`, plus acc-r1.md and the brief. That is one story, with the artifact-store `show` command not run. I also read the five bodies of the KPI stories and diffed each against its `.r4.md`. I checked the tree with `sed`, `grep` and `git log`: the catalogue script, Taskfile.yml, the postgres nextest profile, host.rs `Parameters`, `view.rs` `guard` and `flow`, and `status.rs`.

What I could not establish:
- Whether the writer prints the parameter path as `defined(param.session_id)`. `guard` builds `Predicate::Defined(FactPath)` and prints it through `Predicate::to_node` in ESS, and I did not read that function. bench.yaml:180 shows `defined(param.tag)` only in a fixture.
- I did not run the conformance task, so I could not confirm that the counts bullet passes before and after.
- Out of my lane, not weighed in the verdict: p2 shares `CHANGELOG.md` with the four KPI stories (one line each) and the test count with kpi-test-figures. kpi-release-artefact-figures.md still holds the old row numbers (60-62, 72-73, 63-71), but it is outside the set, so I left it.

```findings
- file: <local path>
  line: 28
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the conformance bullet names `task conform`, which is not a task in the tree; the task is `check:conformance` (Taskfile.yml:96-101), so the check cannot be run as written"
- file: <local path>
  line: 93
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'Lines 52-53 (the exact counts, `0`) do not change' is stale: the test lane's exact counts are table lines 54-55 (scripts/kpi-catalogue.adversary-test.sh:54-55)"
- file: <local path>
  line: 95
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the order sentence names `story:kpi-build-figures` at line 57; the build figure is table line 59"
- file: <local path>
  line: 136
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'the build, docs and ci-job stories edit line 59, 72-73 and 60-62' leaves the docs and ci references stale; they are lines 74-75 and 62-64"
- file: <local path>
  line: 74
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'Line 56 above it is the test lane's' is stale: the test lane's last row is line 58, directly above the build row at line 59"
- file: <local path>
  line: 111
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'story:kpi-ci-job-figures edits lines 60-62' is stale: the ci rows are 62-64 (scripts/kpi-catalogue.adversary-test.sh:62-64), as the same body says at :76"
- file: <local path>
  line: 88
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'this story edits lines 60-62 to the tolerances' is stale: the ci rows are 62-64, as the line above it says; lines 60-61 are the build lane's exact counts"
```
