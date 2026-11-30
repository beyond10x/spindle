---
format: aep.planning-md/3
id: review-result:wave51-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

All five round-1 findings on p2 hold no longer. Four of the five KPI bodies still carry line ranges from the old table.

- story:kpi-test-figures — three row references in the body still use the old table's numbers. The exact counts are at 54-55, not "52-53"; the build row is 59, not "line 57"; and the scope line's "line 59, 72-73 and 60-62" must read 59, 74-75 and 62-64. The edit and scope lines still say 56-58 correctly, so the body now contradicts itself on which rows are whose. Tree: `scripts/kpi-catalogue.adversary-test.sh:54-55,59,62-64,74-75`. (cited) — <local path> :94-95, :136
- story:kpi-build-figures — "Line 56 above it is the test lane's" is wrong. The line above `build.gate.test_build_ms` (59) is 58, `test.postgres.run_ms`; line 56 is `test.workspace.step_ms`. (cited) — <local path> `scripts/kpi-catalogue.adversary-test.sh:56-59`
- story:kpi-docs-figures — it says story:kpi-ci-job-figures "edits lines 60-62". Those lines are now `build.lock.packages` (60), `build.lock.duplicates` (61) and `ci.gate.wall_ms` (62). The ci lane is 62-64, which the same body gives correctly at line 76. (cited) — <local path> `scripts/kpi-catalogue.adversary-test.sh:60-64`
- story:kpi-ci-job-figures — "this story edits lines 60-62" contradicts the "lines 62-64" in the previous sentence of the same decision. Lines 60-61 are the build lane's exact counts, which story:kpi-build-figures owns. As written, the ci story claims two rows of another story's. (cited) — <local path> `scripts/kpi-catalogue.adversary-test.sh:60-64`

Round-1 findings on p2, one by one:
- **`CHANGELOG.md`:** p2-scope.md:19-20 now names it as one line under `[Unreleased]`, shared with the four KPI stories. This is fixed.
- **`kpi/baseline/test.json`:** p2-scope.md:21-24 names the file and the pair, and orders p2 before story:kpi-test-figures. The file is not in the tree (`ls kpi/baseline` shows only `runtime.json`). The order sits in the wave lead's hands, so no edge is recorded, but the collision is named, so it is fixed. kpi-test-figures D3 (:54) already takes the count after the merges.
- **"The fixture" had no antecedent:** it is now D7's `crates/spindle-host/tests/fixtures/omitted-parameter/` (p2-acceptance.md:7). The directory does not exist in the tree, so it is a new file that no one else creates, and `ls` of `fixtures/` shows no name clash.

Files p2 shares with the four wave-51 KPI stories:
- **`CHANGELOG.md`:** p2 adds one line under `[Unreleased]`, which the KPI stories also edit, as the KPI bodies' scope lines say. Named in p2.
- **`kpi/baseline/test.json`:** only with story:kpi-test-figures, and p2 takes nothing. Named in p2.
- **No other shared file:** the KPI bodies name none of these: `view.rs`, `host.rs`, `answer.rs`, `status.rs`, `website/docs/status.md`, `website/data/status.json`, `crates/spindle-host/tests/spindle-host/main.rs`, `postgres.rs` or the fixtures. kpi-docs-figures touches the docs-check line of `pages.yml` and `within.sh`, not the generated pages.
- **PostgreSQL run time:** p2's cases in `postgres.rs` lengthen the lane that `test.postgres.run_ms` samples. Merging p2 before story:kpi-test-figures covers this too.

The KPI line references that do match the tree at c9fd6c7ba:
- **Count check:** `-eq 37` is at line 91.
- **Enum comparison:** it is at 97-101, and the table compare is at 104.
- **Table:** it is at 39-75.
- **Row ranges:** test 54-58, build 59-61, ci 62-64, artefact 65-73 and docs 74-75.
- **In the bodies:** the changed lines in kpi-build-figures (67-68, 72-73, 88, 110-111), kpi-docs-figures (69-70, 73-74, 97, 109-110) and kpi-ci-job-figures (82-83, 86-87, 106, 117) match, except those named above.

p2's own cited lines match the tree: `view.rs:1016,1048` (`holds`, the match), `host.rs:3998-4008` (`held`), `answer.rs:438`, `status.rs:343-346`, `view_field_filters.rs:452`, `adversary-w26-u2/domains/bench.yaml:180`, and `main.rs` holding `mod postgres;`. The ingress file `view_parameters.rs` exists. Both of p2's fixed-fixture and ingress modules are new or p2-only.

Surfaces and reads:
- **Surfaces:** of the 1 item, 1 is placed with cited surfaces (view.rs, host.rs, answer.rs, status.rs, the docs outputs, CHANGELOG.md, the baseline note). 0 are inferred beyond the new fixture and test modules, which are new files. 0 are unplaceable.
- **Reads:** I traced 0 acceptance reads to a producer in the set. p2 reads only `task check:postgres`, `task conform` and `task docs-check`. 0 are recorded by a `depends_on` edge, and none needs one.

What I read: the five p2 files, p2-*.r1.md and par-r1.md, the brief, the four KPI bodies (full text, diffed against `*.r4.md`), and the tree at `wave/50` (c9fd6c7ba): `scripts/kpi-catalogue.adversary-test.sh:36-110`, the p2 citations above, `CHANGELOG.md`, `Taskfile.yml:201`, the `kpi/` and `fixtures/` listings, and the `website/` files tracked by git.

What I could not establish: whether the stale KPI ranges are in your lane to change. The brief calls those bodies "not yours to judge" but asks to check the references, so I raised them as parallel-safety findings on shared-surface naming. Drop them if the four bodies are frozen. Nothing in p2 itself needs changing.

```findings
- file: <local path>
  line: 93
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the body still names the old table rows: the exact counts are lines 54-55 (not 52-53), the build row is 59 (not 57, at :95), and the scope line :136 reads 'line 59, 72-73 and 60-62' where the tree has 59, 74-75 and 62-64 (scripts/kpi-catalogue.adversary-test.sh:54-64,74-75)"
- file: <local path>
  line: 74
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'Line 56 above it is the test lane's' is stale: the line above build.gate.test_build_ms (59) is 58, test.postgres.run_ms (scripts/kpi-catalogue.adversary-test.sh:56-59)"
- file: <local path>
  line: 111
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:kpi-ci-job-figures is said to edit 'lines 60-62'; lines 60-61 are the build lane's exact counts and the ci lane is 62-64 (scripts/kpi-catalogue.adversary-test.sh:60-64), which the same body states at :76"
- file: <local path>
  line: 88
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'this story edits lines 60-62' contradicts 'lines 62-64' in the sentence before it and claims two rows (60-61) of story:kpi-build-figures' lane (scripts/kpi-catalogue.adversary-test.sh:60-64)"
```
