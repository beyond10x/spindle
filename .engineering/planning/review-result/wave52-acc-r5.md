---
format: aep.planning-md/3
id: review-result:wave52-acc-r5
kind: review-result
status: active
title: Plan critic (acceptance), round 5, on wave 52
relations:
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
revision: 1
---
needs-revision

story:kpi-build-figures — the new acceptance line puts its case in "`check:within_fails_over_its_bound` or the adversary script", but this story touches two adversary scripts that read `Taskfile.yml` (`scripts/kpi-catalogue.adversary-test.sh:117-120` copies it; `scripts/gate-scripts.adversary-test.sh:255-297` reads its test task) and never says which one is meant, so a reviewer cannot tell which case to run — <local path>

**What I read:** both revision 5 bodies in full, plus `diff` against revision 4 for each. That is 2 of the 2 ids I was given (story:kpi-build-figures, story:kpi-docs-figures). I did not run `aep plan artifact show`, because the brief supplied these bodies as scratch files. In the tree at 8b0a42925 I checked each line ref the acceptance names:
- `Taskfile.yml:12-46`, `:70-86`, `:93-105` (the `--no-run` line `:98`, `WITHIN_RECORD` `:95-96`, the `rm` `:102`), `:516-550`
- `.github/workflows/pages.yml:17-64`
- `scripts/within.sh:1-50`
- `scripts/kpi-catalogue.adversary-test.sh` (line 59 is `p45`, lines 74-75 are `empty`, the count is at line 91)
- `Cargo.lock`: 336 packages, 14 duplicate names, which matches acceptance line 107
- the output strings in `crates/spindle-kpi/src/rules.rs` and `main.rs`: `kpi: worse <id>`, `not held`, `figures compared`

All of them match.

**What I could not establish:**
- Build line 96, "each read from its own `WITHIN_RECORD` file": the measured directory alone cannot show which file a value came from. The override case in the second half of the line is the only check, so it depends on the finding above.
- Out of my lane (design): on the docs build step, `timeout-minutes: 3` equals the `within.sh 180` bound. The runner can kill the step at the same moment the bound would fail it. And 3 minutes must cover `npm ci` plus `npm run build`, while only the build was measured (38 s).
- Out of my lane (scope): build's Scope names no file for the new override case. It lists `scripts/gate-scripts.adversary-test.sh` only as a "safety fact" that stays untouched.
- No other revision 5 acceptance line fails my lens. The docs line 99-101 names a state before and after (no bound and no timeout now; `within.sh 180 sh -c` under `timeout-minutes: 3` after), plus a case that fails without the timeout.

```findings
- file: <local path>
  line: 98
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the new acceptance line puts its case in \"`check:within_fails_over_its_bound` or the adversary script\", but this story touches two adversary scripts that read `Taskfile.yml` (`scripts/kpi-catalogue.adversary-test.sh:117-120` copies it; `scripts/gate-scripts.adversary-test.sh:255-297` reads its test task) and never says which one is meant, so a reviewer cannot tell which case to run"
```
