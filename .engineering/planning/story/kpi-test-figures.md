---
format: aep.planning-md/3
id: story:kpi-test-figures
kind: story
status: implemented
title: No test is lost and the test steps keep their time, held by the baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: inferred
  path: Cargo.lock
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-kpi/src/baseline.rs
- confidence: cited
  path: crates/spindle-kpi/src/lib.rs
- confidence: inferred
  path: crates/spindle-kpi/src/main.rs
- confidence: inferred
  path: crates/spindle-kpi/src/measure
- confidence: cited
  path: crates/spindle-kpi/src/measure.rs
- confidence: inferred
  path: crates/spindle-kpi/tests
- confidence: cited
  path: ess/kpi/test.json
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: cited
  path: scripts/within.sh
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T06:24:09Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":17}}}
- {from: "proposed", to: "active", at: "2026-11-30T06:24:10Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":17}}}
- {from: "active", to: "implemented", at: "2026-11-30T10:09:25Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":18}}}
---
# No test is lost and the test steps keep their time, held by the baseline

## Outcome

The Gate test step and the PostgreSQL run record their figures through `spindle-kpi record`
(`story:kpi-ratchet-check`), and `task check:kpi` holds them:

| figure | job | kind | better | value from | tolerance |
|---|---|---|---|---|---|
| `test.workspace.tests` | gate | exact | higher | `cargo nextest list` (D2) | 0 |
| `test.workspace.skipped` | gate | exact | lower | the same list | 0 |
| `test.workspace.step_ms` | gate | sampled | lower | `within.sh 120` of the test step | from 20 runs (D4) |
| `test.workspace.slowest_ms` | gate | sampled | lower | the JUnit report | from 20 runs (D4) |
| `test.postgres.run_ms` | postgres | sampled | lower | `within.sh 100` of `check:postgres:run` | from 20 runs (D4) |

All are lane `test`, declared by `story:kpi-catalogue-specified` (variants of
`spindle.kpi_test.Figure`, entries of `ess/kpi/test.json`, D2 option B). This story records them,
adds their values in `kpi/baseline/test.json`, and sets the bands of the sampled ones in
`ess/kpi/test.json` with `task kpi:seed`.

`scripts/within.sh` keeps its bound and its printed line, and also writes the wall time in
milliseconds, one integer, into the file `WITHIN_RECORD` names, when set; `spindle-kpi record <id>
--from-file` turns it into a measurement. `spindle-kpi` gains readers for the nextest list and the
JUnit report, which record through the same writer, so no figure is read by a shell pipeline.

Lines are re-read at 49631a56b (`wave/49` closed), where `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are implemented.

## Why

The owner, 2026-11-29: "Then make sure we never go below it". Measured over 20 `main` runs
(inventory § 2.2): tests grew from 2262 to 2501 (+10.6 %), skipped from 237 to 253; the test step
went from 61.2 s to 71.9-80.4 s, median 72.0 s, max 89.9 s of its 120 s bound (n=18); the
PostgreSQL run 69.0 s median, 52.1 s min, 79.5 s max of its 100 s bound; its slowest test 79-94 %
of its 15 s bound. `within.sh` prints its time and nothing keeps it
(`scripts/within.sh:42-45`); the JUnit report is uploaded nowhere.

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job, one job each: the PostgreSQL figure is measured and checked in the PostgreSQL job,
  the others in the Gate — inferable (inferred from `Taskfile.yml:91-96`; no ess/1 document
  declares it)

## Decisions

- D1: `WITHIN_RECORD=<file>` is read by `within.sh`, which writes one integer and no JSON (round 1:
  no shell script writes a measurement file); the command lines of `Taskfile.yml` stay as they are,
  so `scripts/wasm-cache-key.sh` and the `check:postgres` cases of
  `scripts/gate-scripts.adversary-test.sh:161-247` read them unchanged.
- D2: the test and skip counts come from `cargo nextest list --workspace --locked
  --message-format json` after the `--no-run` build: a test that matches the default filter counts
  as run, one filtered out as ignored counts as skipped. No run is needed, and the count is exact.
- D3: both counts are exact with tolerance 0 (decision 15 of round 1), so a change that adds a test
  takes the new count into `kpi/baseline/test.json` in the same change (`task kpi:take`), as
  `conformance.toml` does for scenarios; two branches that each add tests conflict on that line and
  the later one takes it again. `improved-not-taken` holds for them.
- D4 (replaces the bands of revision 1, round 1 decision 6): each sampled figure is seeded with
  `task kpi:seed` from the last 20 `main` runs read through `gh` when this story is implemented
  (`story:kpi-ratchet-check` D7): the `within:` line of the test step and the ten-slowest lines
  `test:slowest` printed in the Gate logs, and the `within:` line of the PostgreSQL job logs. The
  inventory's spread (step 72.0 / 61.2 / 89.9 s, PostgreSQL 69.0 / 52.1 / 79.5 s, 25 % each) is
  the expected order; the seeded values are the ones committed, with the run ids in `spread`.
  `kpi:seed` reads `RUNS`, a file of `<run-id> <value>` lines (`Taskfile.yml:521-526`); the file
  and the `gh` pipeline that writes it live in the implementor's scratch directory and are not
  committed (the workspace rules § No Python for permanent tools: a temporary helper). The same
  holds for every lane story that seeds a figure.
- D5 (default A): A, `check:postgres:run` runs `check:kpi JOB=postgres LANES=test` after its run;
  the PostgreSQL job is not a required check (inventory § 1.6), so a regression there turns that job
  red without blocking a merge, and the report says so. B: no PostgreSQL figure until the job is
  required, which is the owner's ruleset and not changed here. Its base is named, not defaulted:
  `check:kpi` reads `KPI_AGAINST`, which `ci.yml`'s workflow `env:` sets to `HEAD^1` for every job
  (`story:kpi-ratchet-check` D2), and the PostgreSQL job's checkout holds that commit
  (`fetch-depth: 2`, `ci.yml:146`).
- D6: the test step grows with the tests (61.2 to 80.4 s in 20 runs): a change that takes it past
  its band seeds again with `authorized_by`, and the 120 s bound stays the hard limit.
- D7: the readers are modules `crates/spindle-kpi/src/measure/nextest.rs` and `junit.rs`; the JUnit
  reader may add one XML dependency, which `story:kpi-build-figures` then counts in
  `build.lock.packages`.
- D8 (coordinator's decision after round 1, catalogue D2 option B): the five ids and their
  catalogue entries are declared by `story:kpi-catalogue-specified`; this story touches no ESS
  source and no generated output, and of `ess/` only its own catalogue `ess/kpi/test.json`, whose
  bands `kpi:seed` rewrites. A figure id it finds it needs beyond those five is added to
  `ess/domains/kpi-test.yaml` and `ess/kpi/test.json` with a regeneration, and to the table of
  `scripts/kpi-catalogue.adversary-test.sh`, whose count check (`[ "$n" -eq 37 ]`, line 91) and
  per-lane enum comparison (lines 97-101) move with it; the report states it as a departure.
- D9 (round 3, coordinator's decision): `task check` runs `check:kpi-catalogue-adversary`
  (`Taskfile.yml:31`, `:492-495`), which compares every catalogue line, tolerance included, with
  the table in `scripts/kpi-catalogue.adversary-test.sh` (lines 39-75, compared at line 104). This
  story edits its own lane's lines in the same change as the seed: lines 56-58
  (`test.workspace.step_ms` `p25`, `test.workspace.slowest_ms` `empty`, `test.postgres.run_ms`
  `p25`) take the tolerances `kpi:seed` wrote, in the table's notation (`pN`, `aN`, `pNaN`).
  Lines 54-55 (the exact counts, `0`) do not change. The other lanes' lines are edited by their
  own stories, in the `depends_on` order: this story first, then `story:kpi-build-figures` (line
  59) and `story:kpi-docs-figures` (lines 74-75), then `story:kpi-ci-job-figures` (lines 62-64).

## Acceptance

The test and skip counts, the test step time, the slowest test and the PostgreSQL run time are recorded by their lanes, valued in the test baseline and held by `task check:kpi`.

- `check:within_fails_over_its_bound` (`Taskfile.yml:70-75`) gains a case: with `WITHIN_RECORD`
  set, `within.sh 5 true` writes one integer of milliseconds into the file; without it, it writes no
  file; under 1 s.
- `spindle-kpi measure nextest-list` and `measure junit` have red and green cases in
  `crates/spindle-kpi/tests/spindle-kpi/` on committed sample inputs: run and skipped counts, the
  slowest test and its time, a report with no test refused; each under 60 s.
- `kpi/baseline/test.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_test.Figure`, the sampled ones with their `spread` and the run ids of D4, whose bands
  `ess/kpi/test.json` holds; `task check:kpi` holds the lane (no "not held" line for `test`).
- After the seed, lines 56-58 of the table in `scripts/kpi-catalogue.adversary-test.sh` carry the
  tolerances `ess/kpi/test.json` holds, and `task check:kpi-catalogue-adversary` passes; with one
  of those lines left at its old tolerance in a scratch copy, it fails with `kpi-catalogue-adversary:
  FAIL: table: ess/kpi/test.json is not the table's lane test` (shown, not committed).
- After `task check`, `target/kpi/measured/` holds the four Gate figures of this commit and
  `task check:kpi` passes.
- On the pull request, the Gate passes `task check:kpi` with the sampled figures compared
  (`GITHUB_ACTIONS=true`) and the PostgreSQL job passes `check:kpi JOB=postgres LANES=test`; both
  logs show the compared figures.
- With a scratch change that marks one more test `#[ignore]`, `task check:kpi` fails with `kpi:
  worse test.workspace.skipped` and `kpi: worse test.workspace.tests`, shown in the report and not
  committed.
- The Gate test step stays within 120 s and the PostgreSQL run within 100 s; their times on the
  pull request are reported.

## Scope

Lines read at 49631a56b. Every line is **cited** or **inferred**.

- `scripts/within.sh:42-45` (record), `Taskfile.yml:70-75` (its case) — cited
- `Taskfile.yml`: `check:the_tests_pass_within_the_budget` `:82-87` and `check:postgres:run`
  `:206-224` set `WITHIN_RECORD` and record the figures; `test:slowest` `:89-94` unchanged — cited
- `crates/spindle-kpi/src/main.rs` (the `measure` subcommands), `crates/spindle-kpi/src/measure/`
  (new readers) and its tests; `Cargo.lock` if D7 adds a dependency — inferred
- `kpi/baseline/test.json` (new); `ess/kpi/test.json`, the bands (D8) — cited
- `scripts/kpi-catalogue.adversary-test.sh` lines 56-58, the test lane's sampled tolerances (D9);
  the build, docs and ci-job stories edit line 59, 74-75 and 62-64 after this one, ordered by
  their `depends_on` edges — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched (D8): the ESS sources and the generated projections — inferred
- Not touched: `.github/workflows/ci.yml` (the Gate runs `task check`, `:130-132`; the PostgreSQL
  job runs `task check:postgres`, `:228-230`) — cited
- Would collide with: `story:kpi-build-figures` (`Taskfile.yml` `:82-87`, `crates/spindle-kpi/src/`,
  `within.sh` callers; ordered after this story); `story:kpi-runtime-figures` on
  `kpi/baseline/test.json` and `Cargo.lock`; `story:kpi-catalogue-specified` on
  `ess/kpi/test.json` (ordered before); `story:kpi-docs-figures` reads `WITHIN_RECORD` (ordered
  after) — inferred

## Delivered

Wave 51, unit U2, merged into wave/51 at dec4bb3cc (unit 3ad80105c, adversary merge f74615aa5 of 225093f0f, round 2 49e9e65cc). The Gate's test step records the workspace test and skip counts from the nextest list, its own wall time through `scripts/within.sh` (`WITHIN_RECORD`) and the slowest test from the JUnit report (`spindle-kpi measure nextest-list`, `measure junit`); `check:postgres:run` records its run time and holds it with `check:kpi JOB=postgres LANES=test`. `kpi/baseline/test.json` holds the counts exactly and the three times in bands seeded from 20 CI runs (step 76299 ms, 27 %; slowest 13094 ms, 74 %; PostgreSQL run 69853 ms, 23 %).

The adversary found four red cases: a test the list filters out for another reason than `ignored` was counted nowhere, a binary of status other than `listed` added no tests unrefused, a JUnit report cut after a whole case read as complete, and a first seed wider than the catalogue's band was written without a decision. Round 2 refuses each, and the step removes a leftover time record before `within.sh` runs.

Changed from the plan, during the wave:

- `seed` (`crates/spindle-kpi/src/baseline.rs`) now holds a first seed against the catalogue's band; the step band of 27 % is wider than the catalogue's placeholder of 25 % and is recorded under `approval-record:wave51-approval` (the 20 runs reach 26.4 % above the median).
- The count was taken again after the wave's merges (D3): 2749 tests (819cf0c95). The skipped count moved from 255 to 260 under `approval-record:wave51-approval`: five PostgreSQL cases that the Gate skips without a database and the PostgreSQL job runs.
- The seed took the 20 most recent `main` pushes whose log holds the test step's time line; three of them failed in another job.
- `AGENTS.md` does not yet describe `measure` or `WITHIN_RECORD`; it is outside the story's scope.
