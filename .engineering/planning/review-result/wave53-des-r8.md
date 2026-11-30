---
format: aep.planning-md/3
id: review-result:wave53-des-r8
kind: review-result
status: active
title: Plan critic (design), round 8, on wave 53
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

**What I read:** the diff from r6 to r7, and at a981cd904 the lines revision 7 cites: `pages.yml:53`, `Taskfile.yml:43-46`, `:133-137`. I also diffed wave 52's changes against `origin/main` (a7d2e30e4) for `ci.yml`, `Taskfile.yml` and `.config/nextest.toml`.

- **(1) Gate seed:** wave 52 changed only `Taskfile.yml`, and none of its changes touch `check:macos` or `ci.yml`. So D12 is right to keep seeding macOS from 20 `main` runs and to seed the Gate and docs from re-runs of the pull request's own jobs. `Taskfile.yml:45` (`kpi:measure:build`) and `:135-136` (the build record) are as cited. This closes the open point I raised in round 7.
- **(2) One way to call `spindle-kpi`:** `pages.yml:53` already uses `cargo run -q --locked -p spindle-kpi --`. With all three wall steps calling it the same way, the stub-`cargo` case in the acceptance now covers every wall step.
- **(3) The `measured_by` check:** it reads `ess/kpi/ci.json`, which only this story writes. It does not overlap the existing docs check, which parses `ess/kpi/docs.json` (`gate-scripts.adversary-test.sh:941`).

The set is still one story that can be shown working end to end. Its edges are the same as in round 7: no cycle and no hidden dependency.

**What I could not establish:**
- The `depends_on story:kpi-test-figures` edge and the scope entry for `scripts/kpi-catalogue.adversary-test.sh` are still missing from the store. The coordinator says both go in at approval; until then the order holds transitively through build-figures and docs-figures.
- `ess/domains/kpi-ci.yaml:5` still says "recorded in its last step". This is prose, not shape, and D8 keeps this story off ESS sources.

```findings
[]
```
