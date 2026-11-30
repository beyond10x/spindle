---
format: aep.planning-md/3
id: review-result:kpi-lanes-acc-r5
kind: review-result
status: active
title: Plan critic (acceptance), round 5, on the KPI lane stories
relations:
- reviews: story:kpi-runtime-figures
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-ci-job-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-release-artefact-figures
revision: 1
---
approve (acceptance critic, round 4, re-checked after the coordinator's round-5 edit at kpi-release-artefact-figures.md:103-111, :171-174 and :124-129)

The one open finding, release D8's guard against the first pull-request run, is resolved:

- D8 :103-111 now skips only when `crates/spindle-kpi/Cargo.toml` is missing. It prints `kpi: <tag> has no artefact lane (crates/spindle-kpi/Cargo.toml); nothing held`, skips the build, record and check steps, and passes.
- With the crate present and the baseline missing, as on this story's own first run, the job builds `spindle-kpi`, records all nine figures, uploads `kpi-measured`, and the check prints "not held" (`crates/spindle-kpi/src/rules.rs:214-217`) and passes. This agrees with D5 :87-94 and the acceptance at :185-186.
- The adversary list has the two cases the finding asked for. A `kpi` job with no crate test before the build is red at :171-172. A `kpi` job that skips record and upload when only the baseline is missing is red at :172-173. The pre-story backfill case at :175-177 matches D8's printed line.
- D9 B (:124-129) names lines 63-71 and says they are edited only after `story:kpi-ci-job-figures` (lines 60-62) and `story:kpi-docs-figures` (lines 72-73) have merged, with main merged first. It is conditional on D1 B and orders by timing, not by a `depends_on` edge (the store has none from release to those two). That is a coordination matter for parallel safety, not an acceptance defect.

Every other round-3 and round-4 item stands as judged in my first report. The round-3 acceptance findings (D5 `LANES`, scratch-case flags, D4 `--bytes-of` on the member, D8 backfill) are resolved. The seed-against-table findings of des-r3 and par-r3 are resolved in the test, build, ci-job and docs stories. The docs D10 `pages_departures` shape holds against `scripts/gate-scripts.adversary-test.sh:695`.

Files shared with story:run-reads-cloudspec-events-environment (wave 50):
- `CHANGELOG.md`: all six lane stories add one line each.
- `kpi/baseline/test.json`: the later of the wave 50 story and the test, runtime and build stories takes the exact test count again.
- `Cargo.toml` and `Cargo.lock`: only if the wave 50 story changes a dependency. A `Cargo.toml` edit then runs the release workflow (D10) and moves the lock figures.
- `kpi/baseline/artefact.json`: the wave 50 story changes `spindle-cli`, so the binary sizes move until the release pull request takes them in.
- No lane story edits `crates/spindle-cli`.

What I read: 6 artifacts (the six files in `stories-r4`, whole, not opened through the store), the brief, the four round-3 verdicts, and the coordinator's round-5 note, with release D8, D9 and the acceptance re-read after it. Tree files at 49631a56b via `git show`: `release.yml`, `AGENTS.md` § Cutting a release, `Taskfile.yml`, `crates/spindle-kpi/src/main.rs`, `scripts/kpi-catalogue.adversary-test.sh`, `scripts/gate-scripts.adversary-test.sh`, `pages.yml`. The `depends_on` edges are from `aep plan artifact graph`.

What I could not establish:
- Whether the three-outcome headline sentences are one statement (release :159); rounds 2 and 3 let the pattern pass and I have not raised it.
- Out of lane (design): how `kpi:take` treats a pull-request run's merge commit under its staleness rule; where D11's `git show "$GITHUB_SHA:…"` writes the file for `spindle-kpi check` to read.
- Out of lane (parallel safety): the adjacent table hunks (54-56 and 57; 60-62 and 72-73) rely on `depends_on` order alone.

```findings
[]
```
