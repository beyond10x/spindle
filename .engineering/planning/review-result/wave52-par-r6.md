---
format: aep.planning-md/3
id: review-result:wave52-par-r6
kind: review-result
status: active
title: Plan critic (parallel safety), round 6, on wave 52
relations:
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
revision: 1
---
approve

Both findings from my last report are fixed, and the round-6 changes add no new collision between the two stories.

- **Finding 1 (the shared catalogue table) is fixed.** Each story now names the other. Build D7 (kpi-build-figures.md:86-89) and docs D9 (kpi-docs-figures.md:85-89) say they edit line 59 and lines 74-75 of `scripts/kpi-catalogue.adversary-test.sh`, 14 lines apart, and that the wave merge runs `check:kpi-catalogue-adversary` after both. Those rows are at the same lines in the tree, so the two hunks merge without a conflict.
- **Finding 2 (the unnamed adversary script) is fixed.** kpi-build-figures.md:100 now puts the case in `check:within_fails_over_its_bound` at `Taskfile.yml:76-86`. That is the WITHIN_RECORD block of the task, which starts at `:70`. The docs story leaves `Taskfile.yml` alone (kpi-docs-figures.md:143), and the build body no longer names an adversary script for this case.
- **The `timeout-minutes: 4` change** is in `pages.yml`, which only the docs story edits, so it creates no shared surface.

Both stories are placed from cited surfaces. Each one's `check:kpi-catalogue-adversary` acceptance reads the other's catalogue file and table rows. Neither needs a `depends_on` edge, because each story changes its own catalogue and its own rows in one change, so the check passes whichever merges first. No `depends_on` edge joins the two stories.

**What I read:** the revised D3, D7, D9 and acceptance lines of both stories, `Taskfile.yml:70-87` and `pages.yml:17-21` in the tree at 8b0a42925.

**What I could not establish:**
- Outside my lane: the job's 15-minute limit has to cover the page check's 11 minutes, the build's 4 and its other steps (checkout, toolchain, cache, record, check). Whether that fits is a question for the design or acceptance critic.
- `CHANGELOG.md` gets one line from each story. That is the store's usual practice, so I don't count it as a finding.

```findings
[]
```
