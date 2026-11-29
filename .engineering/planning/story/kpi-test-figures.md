---
format: aep.planning-md/3
id: story:kpi-test-figures
kind: story
status: draft
title: No test is lost and the test steps keep their time, held by the baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
scope:
- confidence: inferred
  path: Cargo.lock
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-kpi/src/main.rs
- confidence: inferred
  path: crates/spindle-kpi/src/measure
- confidence: inferred
  path: crates/spindle-kpi/tests
- confidence: cited
  path: ess/kpi/test.json
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: scripts/within.sh
revision: 7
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

Lines are read at fca2e6444 (`wave/47`); outside the planning store the tree equals 0ee48e922.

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
  `scripts/gate-scripts.adversary-test.sh:183-219` read them unchanged.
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
- D5 (default A): A, `check:postgres:run` runs `check:kpi JOB=postgres LANES=test` after its run;
  the PostgreSQL job is not a required check (inventory § 1.6), so a regression there turns that job
  red without blocking a merge, and the report says so. B: no PostgreSQL figure until the job is
  required, which is the owner's ruleset and not changed here. Its base is named, not defaulted:
  `check:kpi` reads `KPI_AGAINST`, which `ci.yml`'s workflow `env:` sets to `HEAD^1` for every job
  (`story:kpi-ratchet-check` D2), and the PostgreSQL job's checkout holds that commit
  (`fetch-depth: 2`, `ci.yml:145`).
- D6: the test step grows with the tests (61.2 to 80.4 s in 20 runs): a change that takes it past
  its band seeds again with `authorized_by`, and the 120 s bound stays the hard limit.
- D7: the readers are modules `crates/spindle-kpi/src/measure/nextest.rs` and `junit.rs`; the JUnit
  reader may add one XML dependency, which `story:kpi-build-figures` then counts in
  `build.lock.packages`.
- D8 (coordinator's decision after round 1, catalogue D2 option B): the five ids and their
  catalogue entries are declared by `story:kpi-catalogue-specified`; this story touches no ESS
  source and no generated output, and of `ess/` only its own catalogue `ess/kpi/test.json`, whose
  bands `kpi:seed` rewrites. A figure id it finds it needs beyond those five is added to
  `ess/domains/kpi-test.yaml` and `ess/kpi/test.json` with a regeneration, and the report states
  it as a departure.

## Acceptance

The test and skip counts, the test step time, the slowest test and the PostgreSQL run time are recorded by their lanes, valued in the test baseline and held by `task check:kpi`.

- `check:within_fails_over_its_bound` (`Taskfile.yml:65-70`) gains a case: with `WITHIN_RECORD`
  set, `within.sh 5 true` writes one integer of milliseconds into the file; without it, it writes no
  file; under 1 s.
- `spindle-kpi measure nextest-list` and `measure junit` have red and green cases in
  `crates/spindle-kpi/tests/spindle-kpi/` on committed sample inputs: run and skipped counts, the
  slowest test and its time, a report with no test refused; each under 60 s.
- `kpi/baseline/test.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_test.Figure`, the sampled ones with their `spread` and the run ids of D4, whose bands
  `ess/kpi/test.json` holds; `task check:kpi` holds the lane (no "not held" line for `test`).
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

Lines read at fca2e6444. Every line is **cited** or **inferred**.

- `scripts/within.sh:42-45` (record), `Taskfile.yml:65-70` (its case) — cited
- `Taskfile.yml`: `check:the_tests_pass_within_the_budget` `:77-82` and `check:postgres:run`
  `:201-219` set `WITHIN_RECORD` and record the figures; `test:slowest` `:84-89` unchanged — cited
- `crates/spindle-kpi/src/main.rs` (the `measure` subcommands), `crates/spindle-kpi/src/measure/`
  (new readers) and its tests; `Cargo.lock` if D7 adds a dependency — inferred
- `kpi/baseline/test.json` (new); `ess/kpi/test.json`, the bands (D8) — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched (D8): the ESS sources and the generated projections — inferred
- Not touched: `.github/workflows/ci.yml` (the Gate runs `task check`, `:129-131`; the PostgreSQL
  job runs `task check:postgres`, `:227-229`) — cited
- Would collide with: `story:kpi-build-figures` (`Taskfile.yml` `:77-82`, `crates/spindle-kpi/src/`,
  `within.sh` callers; ordered after this story); `story:kpi-runtime-figures` on
  `kpi/baseline/test.json` and `Cargo.lock`; `story:kpi-catalogue-specified` on
  `ess/kpi/test.json` (ordered before); `story:kpi-docs-figures` reads `WITHIN_RECORD` (ordered
  after) — inferred
