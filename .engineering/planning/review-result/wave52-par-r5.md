---
format: aep.planning-md/3
id: review-result:wave52-par-r5
kind: review-result
status: active
title: Plan critic (parallel safety), round 5, on wave 52
relations:
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
revision: 1
---
needs-revision

story:kpi-docs-figures — this story and story:kpi-build-figures, which run side by side in wave 52, both edit the table in `scripts/kpi-catalogue.adversary-test.sh` (docs at lines 74-75, build at line 59; cited in both bodies). D9 names every other editor of that table, the earlier story:kpi-test-figures and the later story:kpi-ci-job-figures, but not kpi-build-figures. Build's D7 likewise names only line 58's owner. Neither body says the two hunks are 14 lines apart and merge cleanly. — <local path> <local path> <local path>

story:kpi-build-figures — revision 5 adds an acceptance case that goes "in `check:within_fails_over_its_bound` or the adversary script" without saying which script or where in it, and Scope lists no new case in either adversary script (inferred). Both candidate scripts are files kpi-docs-figures also edits: its table lines in `kpi-catalogue.adversary-test.sh`, and its D7 case in the `pages.yml` section of `gate-scripts.adversary-test.sh`. That section is the last one in the file (:645-887, just before `rm -rf "$work"` at :888), so a case added at the end of the script lands in the same place as docs' case. — <local path> <local path> <local path>

Either finding can be fixed in one of two ways: a sentence or ordering edge that names the shared file as its reason, or a body that pins its hunk away from the other story's. For the second finding, pin the case to `Taskfile.yml`'s `check:within_fails_over_its_bound`, which only build edits, or to the Taskfile section of `gate-scripts.adversary-test.sh` (:248-305).

**What I read:** 2 artifacts, both revision 5 bodies and their diffs against `*.r4.md`.
- Commands: `aep plan artifact graph`, and `git grep`/`sed` on the tree at 8b0a42925.
- Tree files: `Taskfile.yml:12-110,540-552`, `scripts/kpi-catalogue.adversary-test.sh:50-110`, `scripts/gate-scripts.adversary-test.sh` (structure, :240-300, :640-894) and `CHANGELOG.md`.
- Earlier parallel-safety results: `review-result/kpi-lanes-par-r4.md`, `review-result/wave51-par-r2.md` and `review-result/wave51-par-r3.md`.
- Surfaces: 2 items placed from cited surfaces, 0 placed only by inference (the second finding's surface is inferred), 0 unplaceable.
- Acceptance reads: 2 traced to a producer in the set. Each story's `check:kpi-catalogue-adversary` acceptance reads the other's `ess/kpi/<lane>.json` and table rows. 0 are recorded by a `depends_on` edge, and none needs one: each story changes its own catalogue and its own rows in one change, so the check holds whichever order they merge in.
- No `depends_on` edge joins the two stories. Both are edges from story:kpi-ci-job-figures, which is outside the set.

**What I could not establish:**
- Which "adversary script" build's acceptance means.
- `CHANGELOG.md` (not counted as a finding): both stories add one line under `[Unreleased]` / `### Added`. kpi-lanes-par-r4 accepted this as the store's convention. Commit c9fd6c7ba shows it already merged to the wrong place once in this epic: wave 50's two KPI entries, one ended up under Fixed.
- Out of my lane, for the acceptance or design critic: whether docs' `--against HEAD^1` check passes on the first pull request, when `HEAD^1` has no `kpi/baseline/docs.json`.

```findings
- file: <local path>
  line: 81
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "this story and story:kpi-build-figures run side by side in wave 52 and both edit the table of scripts/kpi-catalogue.adversary-test.sh (docs lines 74-75, build line 59, cited in both bodies); D9 names every other editor of that table (story:kpi-test-figures before, story:kpi-ci-job-figures after) but not story:kpi-build-figures, and build D7 likewise names only line 58's owner, so neither body says the two hunks are 14 lines apart and merge cleanly"
- file: <local path>
  line: 98
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "inferred surface: revision 5 adds an acceptance case 'in check:within_fails_over_its_bound or the adversary script' without saying which script or where, and Scope lists no new case in either adversary script; both candidates are files story:kpi-docs-figures also edits (its table lines in kpi-catalogue.adversary-test.sh, its D7 case in the pages.yml section of gate-scripts.adversary-test.sh, which is that file's last section, :645-887, before rm -rf \"$work\" at :888), so a case added at the end lands in the same place as docs' case"
```
