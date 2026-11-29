---
format: aep.planning-md/3
id: review-result:wave47-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision

## Findings

story:macos-lanes-within-budget — this story and story:docs-page-check-cached, planned side by side in the first wave, both edit `scripts/gate-scripts.adversary-test.sh` in one region (this one rewrites the nextest pin check `:168-175` and adds cases, cited; docs-page-check-cached adds its case "beside the `ci.yml` cases `:163-`", inferred), story:kpi-docs-figures adds a case to the same script with no edge to this story, and no collision list names the other side; record an ordering edge with that file as its reason, or move one set of cases into a script of its own — .engineering/planning/story/macos-lanes-within-budget.md:86, .engineering/planning/story/docs-page-check-cached.md:71, .engineering/planning/story/kpi-docs-figures.md:79

story:macos-lanes-within-budget — its scope adds task `check:macos` to `Taskfile.yml` (cited) but its collision list omits that file, while story:kpi-catalogue-specified (same first wave), story:kpi-ratchet-check, story:kpi-test-figures, story:kpi-build-figures and story:kpi-gate-binary-figure also edit `Taskfile.yml` (cited in each) with no depends_on edge to this story and without naming it; name the file and the five stories, and either order them or keep `check:macos` in a part of the file (or an included Taskfile) none of them touches — .engineering/planning/story/macos-lanes-within-budget.md:84, .engineering/planning/story/macos-lanes-within-budget.md:90, .engineering/planning/story/kpi-catalogue-specified.md:127

story:kpi-ratchet-check — it edits the Gate step of `.github/workflows/ci.yml` `:129-131` (cited) while story:macos-lanes-within-budget edits the macOS job and adds install steps in the same file (cited), no depends_on edge orders the two (macOS is first-wave only by depth, so a long macOS story runs beside this one), and neither collision list names the other — .engineering/planning/story/kpi-ratchet-check.md:119, .engineering/planning/story/kpi-ratchet-check.md:124, .engineering/planning/story/macos-lanes-within-budget.md:81

story:kpi-gate-binary-figure — its size reader lands in `crates/spindle-kpi/src/measure/` "unless story:kpi-release-artefact-figures landed `scripts/kpi-size.sh` first", yet no depends_on edge orders the two and the edges put both in the same round after kpi-ratchet-check, so its surface (a Rust reader beside the kpi-test-figures readers, or a call into a script that does not exist yet) is undecided until merge; record the edge to the release story or fix the surface to one of the two — .engineering/planning/story/kpi-gate-binary-figure.md:75, .engineering/planning/story/kpi-release-artefact-figures.md:61

story:kpi-ci-job-figures — it adds `--lane` in `crates/spindle-kpi/src/` and edits `check:kpi` in `Taskfile.yml` (inferred) while story:kpi-build-figures adds readers under `crates/spindle-kpi/src/measure/` (the same binary, inferred) and edits `Taskfile.yml` (cited), no depends_on edge orders the two and neither collision list names the other — .engineering/planning/story/kpi-ci-job-figures.md:98, .engineering/planning/story/kpi-ci-job-figures.md:101, .engineering/planning/story/kpi-build-figures.md:85

story:kpi-ci-job-figures — D2 sets `ci.gate.wall_ms` from `main` runs measured after the stories that change a job time, but story:kpi-build-figures (adds the metadata task, two readers and their time to `task check`) and story:kpi-runtime-figures (adds a test binary to the Gate test step) also change the Gate wall time and no depends_on edge runs from this story to either — .engineering/planning/story/kpi-ci-job-figures.md:60-62, .engineering/planning/story/kpi-build-figures.md:76, .engineering/planning/story/kpi-runtime-figures.md:100

## The first wave

macos-lanes-within-budget, docs-page-check-cached and kpi-catalogue-specified: no reader beside its producer among them. Two unnamed collisions: macOS x docs-page on `scripts/gate-scripts.adversary-test.sh` (same line region, finding 1, blocker) and macOS x catalogue on `Taskfile.yml` (separate hunks: `check:macos` near `:84-89`/`:201-219` against `:7`, `:11-41`, `:341-383`; finding 2, warning). docs-page x catalogue share only `CHANGELOG.md`.

Rounds the depends_on edges derive: R1 {macos-lanes, docs-page, catalogue}, R2 {ratchet-check}, R3 {runtime, test, release-artefact, gate-binary}, R4 {build, docs-figures}, R5 {ci-job}. macOS and docs-page are ordered against nothing but ci-job (and docs-figures for docs-page), so they can overlap R2-R4 (findings 1-3). R3: gate-binary x test-figures share `Taskfile.yml` `check` and `crates/spindle-kpi/src/measure/`, named by gate-binary; gate-binary x release-artefact is finding 4. R4: build x docs-figures share only the baseline. R5: findings 5 and 6.

## What I read

11 stories and epic:kpi-ratchet at fca2e6444: `aep plan artifact show` on each, `aep plan artifact relations`, `aep plan artifact waves`, the story files under .engineering/planning/story/, and Taskfile.yml, .github/workflows/ci.yml, .github/workflows/pages.yml, .config/nextest.toml, scripts/gate-scripts.adversary-test.sh, Cargo.toml, CHANGELOG.md, crates/spindle-docs. Surfaces: 11 cited (every body has a Scope section with cited paths; the spindle-kpi crate paths are inferred), 0 inferred-only, 0 unplaceable. Acceptance reads traced to a producer in the set: 18; recorded by a depends_on edge: 15 (missing: gate-binary to release-artefact, ci-job to build, ci-job to runtime).

## What I could not establish

- Relayed from the CLI, not a finding: none of the 11 stories has a `scope:` field, so `aep plan artifact waves` lists all 11 under `unassessed` and never places them; the first wave is derived from body text by hand. 235 other stories in the store carry `scope:`.
- `CHANGELOG.md` `### Added` is edited by all 11 (inferred in each); left as the store convention, for a person to accept.
- `kpi/baseline.json` is edited by 8 stories; each names "every lane story" generically, so it is admitted. The exact `test.workspace.tests` line moves with every story that adds a Rust test (runtime-figures in the same round as test-figures); kpi-test-figures D3 admits the retake.
- Out of lane (design): gate-binary and release-artefact set `percent: 1` against epic D2; the new spindle-host test binary of runtime-figures falls inside the macOS `default-filter` package list and runs on macOS with its counting allocator (inferred).

```findings
- file: .engineering/planning/story/macos-lanes-within-budget.md
  line: 86
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "this story and story:docs-page-check-cached, planned side by side in the first wave, both edit scripts/gate-scripts.adversary-test.sh in one region (this one rewrites the nextest pin check :168-175 and adds cases, cited; docs-page-check-cached adds its case beside the ci.yml cases :163-, inferred), story:kpi-docs-figures adds a case to the same script with no edge to this story, and no collision list names the other side; record an ordering edge with that file as its reason, or move one set of cases into a script of its own"
- file: .engineering/planning/story/macos-lanes-within-budget.md
  line: 90
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "its scope adds task check:macos to Taskfile.yml (cited) but its collision list omits that file, while story:kpi-catalogue-specified (same first wave), story:kpi-ratchet-check, story:kpi-test-figures, story:kpi-build-figures and story:kpi-gate-binary-figure also edit Taskfile.yml (cited in each) with no depends_on edge to this story and without naming it; name the file and the five stories, and either order them or keep check:macos in a part of the file (or an included Taskfile) none of them touches"
- file: .engineering/planning/story/kpi-ratchet-check.md
  line: 119
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "it edits the Gate step of .github/workflows/ci.yml :129-131 (cited) while story:macos-lanes-within-budget edits the macOS job and adds install steps in the same file (cited), no depends_on edge orders the two (macOS is first-wave only by depth, so a long macOS story runs beside this one), and neither collision list names the other"
- file: .engineering/planning/story/kpi-gate-binary-figure.md
  line: 75
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "its size reader lands in crates/spindle-kpi/src/measure/ unless story:kpi-release-artefact-figures landed scripts/kpi-size.sh first, yet no depends_on edge orders the two and the edges put both in the same round after kpi-ratchet-check, so its surface (a Rust reader beside the kpi-test-figures readers, or a call into a script that does not exist yet) is undecided until merge; record the edge to the release story or fix the surface to one of the two"
- file: .engineering/planning/story/kpi-ci-job-figures.md
  line: 98
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "it adds --lane in crates/spindle-kpi/src/ and edits check:kpi in Taskfile.yml (inferred) while story:kpi-build-figures adds readers under crates/spindle-kpi/src/measure/ (the same binary, inferred) and edits Taskfile.yml (cited), no depends_on edge orders the two and neither collision list names the other"
- file: .engineering/planning/story/kpi-ci-job-figures.md
  line: 60
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D2 sets ci.gate.wall_ms from main runs measured after the stories that change a job time, but story:kpi-build-figures (adds the metadata task, two readers and their time to task check) and story:kpi-runtime-figures (adds a test binary to the Gate test step) also change the Gate wall time and no depends_on edge runs from this story to either"
```
