---
format: aep.planning-md/3
id: review-result:wave52-sco-r5
kind: review-result
status: active
title: Plan critic (scope), round 5, on wave 52
relations:
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
revision: 1
---
approve

**What I read:** 2 items (revision 5 of each, compared line by line with revision 4) and the parent epic. Commands: `aep plan artifact show epic:kpi-ratchet` and `aep plan artifact graph` in the wave-51 tree at 8b0a42925; `grep` for these figure ids across the other stories under `.engineering/planning/story/`; the scoper reports. In the tree I read `Taskfile.yml:93-105` and `:520-552`, `scripts/kpi-catalogue.adversary-test.sh:50-80`, `ess/kpi/build.json` and `ess/kpi/docs.json`.

**Coverage:** I took 11 promises from the epic (`.engineering/planning/epic/kpi-ratchet.md`) for the lanes these two stories serve, and all 11 trace to an item.
- **Build figures (`:43-46`):** the test-build time, the lock's package count and its duplicate versions are claimed by `story:kpi-build-figures`. "No compile-unit figure" is that story's D2.
- **Docs figures (`:51`):** "the docs build and the generated-page check's time" is claimed by `story:kpi-docs-figures`.
- **"Each lane's change records its figures and adds their baseline values" (`:26`):** both stories (build Outcome; docs Outcome and D1).
- **Wall-clock baselines seeded in the adding change (`:52-53`):** build D3 and docs D1.
- **Band set from the last 20 `main` runs (`:73`):** build D3 and docs D1. For `docs.page_check_ms` the docs story seeds from the warm runs since `story:docs-page-check-cached` merged instead. It states that departure and gives the reason, so it is not a silent narrowing.
- **The check runs inside the job each figure belongs to, with no required check changed:** the build figures through `check:kpi` (the Gate's lanes, `Taskfile.yml:524-525`); the docs figures through the check step in Build documentation (docs D6).
- **No ESS source touched (epic D4):** build D6 and docs D8.
- **Epic D3, the page check no longer compiles `spindle-cli` without a cache:** claimed outside this set by `story:docs-page-check-cached` (implemented).

**Overlap:** no figure is claimed twice. `ci.docs.wall_ms` stays with `story:kpi-ci-job-figures` (docs D6).

**Reach:** nothing in revision 5 goes beyond the epic. Each addition guards the story's own change:
- build D1's file override and its new acceptance, which keeps `test.workspace.step_ms` correct;
- docs D3's `timeout-minutes: 3` and `sh -c`;
- docs D3a's `${{ runner.temp }}` path;
- docs D5's exact `if:`.

**What I could not establish:**
- Out of my lane (design or acceptance): in docs D3, `timeout-minutes: 3` is 180 s, the same as the `within.sh 180` bound. The step timeout therefore ends the step at about the moment the `within.sh` bound would fail it, so that bound may never be what fails the step.
- Out of my lane (parallel safety): docs D9 says `story:kpi-ci-job-figures` edits lines 62-64 later. In the tree, lines 62 and 64 already hold `p20` and `p37`.
- Everything else: none.

```findings
[]
```
