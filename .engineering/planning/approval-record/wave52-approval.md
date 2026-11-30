---
format: aep.planning-md/3
id: approval-record:wave52-approval
kind: approval-record
status: accepted
title: Wave 52 holds the build and docs figures
relations:
- decides: story:kpi-build-figures
- decides: story:kpi-docs-figures
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-30T08:39:45Z", actor: "human:operator", revision: 2}
---
Wave 52 takes `story:kpi-build-figures` (U1) and `story:kpi-docs-figures` (U2). The coordinator approved them on 2026-11-30 under the owner's standing order that spindle keeps moving and the owner's order that spindle holds key figures it never goes below (`epic:kpi-ratchet`).

U1 records the Gate's test-build time from the `--no-run` build into its own record file, and the package and duplicate-version counts of `Cargo.lock` through `spindle-kpi measure lock`, held by `kpi/baseline/build.json`. U2 records the time of the generated-page check and of the docs build in Build documentation and holds them with `spindle-kpi check --job docs --lane docs`, against `kpi/baseline/docs.json`.

Plan review: revision 4 of both bodies was approved by four critic agents in round 5 (recorded at wave 50). Before this wave, two scopers re-read both at 8b0a42925, after `story:kpi-test-figures` landed, and found that the build time would have been written into the test step's record file and then removed, that `seed` now refuses a band wider than the catalogue's, that `within.sh` does not stop a command at its bound, and moved line references. Revision 5 records the build time in its own file with a guard case, adds `timeout-minutes` and `sh -c` to the docs build, puts the docs record files under the runner's temporary directory, states the exact `if:` of the cargo steps, and rewrites both Scope sections. Scope and design approved revision 5. Acceptance asked to name one home for the build story's guard case and parallel safety to name the shared catalogue table in both bodies; both approved in round 6.

`story:kpi-ci-job-figures` depends on both and waits for wave 53. Merge order U1, U2.
