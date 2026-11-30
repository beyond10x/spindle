---
format: aep.planning-md/3
id: review-result:wave52-acc-r6
kind: review-result
status: active
title: Plan critic (acceptance), round 6, on wave 52
relations:
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
revision: 1
---
approve

My one finding from round 5 is resolved. Line 98 of the build story now names a single place for the case: `check:within_fails_over_its_bound` (`Taskfile.yml:76-86`). That task runs inside `task check` (`Taskfile.yml:20`), and lines 76-86 are its `WITHIN_RECORD` block, so a reviewer knows which case to run.

**What I read:** both round-6 bodies, 2 of the 2 ids I was given (story:kpi-build-figures, story:kpi-docs-figures). I read the build story's Acceptance and D7, and the docs story's D3, D7, D9, Acceptance and the Scope line about D3. I did not run `aep plan artifact show`; the bodies came as scratch files.

**What I could not establish:**
- I did not re-check D7 and D9's new note that lines 59 and 74-75 of the catalogue table are edited side by side; whether the two edits collide belongs to the parallel-safety critic. The acceptance lines about the table did not change.
- The docs build step's `timeout-minutes` is now 4 instead of 3. The acceptance line about that step stays checkable: the value is in `pages.yml`, and the D7 case fails when it is missing.

```findings
[]
```
