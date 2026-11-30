---
format: aep.planning-md/3
id: review-result:wave53-acc-r8
kind: review-result
status: active
title: Plan critic (acceptance), round 8, on wave 53
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

I read revision 7 of the one artifact, `story:kpi-ci-job-figures`, diffed against `kpi-ci-job-figures.r6.md` (the changed hunks at D12, D14 and the Acceptance section, `kpi-ci-job-figures.md:124-180`). I had already checked the tree lines it cites (`Taskfile.yml:45`, `:135-136`, `pages.yml:53`, `:73`) in round 7.

**Round 7 finding, fixed:** the new Acceptance line at `kpi-ci-job-figures.md:177-180` now checks the D10 rewrite of `measured_by` in two ways. It names a grep of the field, and it adds a case in `gate-scripts.adversary-test.sh` that fails on a stub catalogue still saying "in the last step". The case sits in the script `task check` runs, so if the real tree is left unchanged, `task check` fails.

**Other changes:**
- **D14:** all three wall steps now call `cargo run -q --locked -p spindle-kpi --`. That matches the stub-`cargo` case, so last round's open question about how the Gate's wall step calls `spindle-kpi` is settled.
- **D12 and the spread line (`:172-176`):** the Gate's run count now depends on whether 20 cache-restored `main` runs after wave 52 exist. A checker can still tell which applies: the report lists the run ids, and pull request attempts are written as `<id>/<attempt>`. The D12 problem I raised last round as outside my lane is gone, because the Gate is now seeded from runs that include wave 52's work.

**Could not establish:**
- Whether wave 52 changed any step of the macOS job between the checkout and the wall step. D12 still seeds macOS from `main` runs before wave 52. That is scope or design, not acceptance.

```findings
[]
```
