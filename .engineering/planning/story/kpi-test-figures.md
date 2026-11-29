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
revision: 1
---
# No test is lost and the test steps keep their time, held by the baseline

## Outcome

The Gate test step and the PostgreSQL run write their figures, and `task check:kpi` holds them:

| figure | lane / job | kind | better | value from | tolerance |
|---|---|---|---|---|---|
| `test.workspace.tests` | test / gate | exact | higher | `cargo nextest list` (D2) | 0 |
| `test.workspace.skipped` | test / gate | exact | lower | the same list | 0 |
| `test.workspace.step_ms` | test / gate | sampled | lower | `within.sh 120` of the test step | 25 % (D4) |
| `test.workspace.slowest_ms` | test / gate | sampled | lower | the JUnit report | from 20 runs (D4) |
| `test.postgres.run_ms` | test / postgres | sampled | lower | `within.sh 100` of `check:postgres:run` | 25 % (D4) |

`scripts/within.sh` keeps its bound and its printed line, and also writes the wall time in
milliseconds into the file `WITHIN_RECORD` names, when set. `spindle-kpi` gains readers for the
nextest list and the JUnit report, so no figure is read by a shell pipeline.

Lines are read at 0ee48e922 (`wave/47`).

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

- D1: `WITHIN_RECORD=<file>` is read by `within.sh`; the command lines of `Taskfile.yml` stay as
  they are, so `scripts/wasm-cache-key.sh` and the `check:postgres` cases of
  `scripts/gate-scripts.adversary-test.sh:183-200` read them unchanged.
- D2: the test and skip counts come from `cargo nextest list --workspace --locked
  --message-format json` after the `--no-run` build: a test that matches the default filter counts
  as run, one filtered out as ignored counts as skipped. No run is needed, and the count is exact.
- D3 (default A): A, as the epic says, both counts are exact with tolerance 0, so a change that adds
  a test takes the new count into the baseline in the same change (`task kpi:take`), as
  `conformance.toml` does for scenarios; two branches that each add tests then conflict on that
  line and one takes it again after the other merges. B: the counts keep tolerance 0 for a loss
  and are not `improved-not-taken` when they grow; that needs a field the catalogue does not have.
- D4: the sampled bands follow `story:kpi-catalogue-specified` D5 over the 20 `main` runs of the
  inventory (`steplogs.tsv`): step 72.0 s median, 61.2 s min, 89.9 s max gives 25 %; PostgreSQL
  69.0 / 52.1 / 79.5 s gives 25 %. The slowest-test spread is read from the ten-slowest lines
  `test:slowest` printed in the same 20 Gate logs (`gh run view --log`), and recorded in `spread`.
- D5 (default A): A, `check:postgres:run` runs `check:kpi JOB=postgres` after its run; the
  PostgreSQL job is not a required check (inventory § 1.6), so a regression there turns that job red
  without blocking a merge, and the report says so. B: no PostgreSQL figure until the job is
  required, which is the owner's ruleset and not changed here.
- D6: the test step grows with the tests (61.2 to 80.4 s in 20 runs): a change that takes it past
  its band takes a worse value with `authorized_by`, and the 120 s bound stays the hard limit.

## Acceptance

The test and skip counts, the test step time, the slowest test and the PostgreSQL run time are written by their lanes and held by `task check:kpi`.

- `check:within_fails_over_its_bound` (`Taskfile.yml:65-70`) gains a case: with `WITHIN_RECORD`
  set, `within.sh 5 true` writes one integer of milliseconds into the file; without it, it writes no
  file; under 1 s.
- `spindle-kpi measure nextest-list` and `measure junit` have red and green cases in
  `crates/spindle-kpi/tests/spindle-kpi/` on committed sample inputs: run and skipped counts, the
  slowest test and its time, a report with no test refused; each under 60 s.
- After `task check`, `target/kpi/measured/test.json` holds the four Gate figures and
  `kpi/baseline.json` holds all five with their `spread` (sampled) or tolerance 0 (exact).
- On the pull request, the Gate passes `task check:kpi` with the sampled figures compared
  (`GITHUB_ACTIONS=true`) and the PostgreSQL job passes `check:kpi JOB=postgres`; both logs show the
  compared figures.
- With a scratch change that marks one more test `#[ignore]`, `task check:kpi` fails with `kpi:
  worse test.workspace.skipped` and `kpi: worse test.workspace.tests`, shown in the report and not
  committed.
- The Gate test step stays within 120 s and the PostgreSQL run within 100 s; their times on the
  pull request are reported.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `scripts/within.sh:42-45` (record), `Taskfile.yml:65-70` (its case) — cited
- `Taskfile.yml`: `check:the_tests_pass_within_the_budget` `:77-82` and `check:postgres:run`
  `:201-219` set `WITHIN_RECORD` and write the figures; `test:slowest` `:84-89` unchanged — cited
- `crates/spindle-kpi/src/measure/` (new readers) and its tests — inferred
- `kpi/baseline.json` — cited; `CHANGELOG.md` — inferred
- Not touched: `.github/workflows/ci.yml` (the Gate runs `task check`, `:129-131`; the PostgreSQL
  job runs `task check:postgres`, `:227-229`) — cited
- Would collide with: `story:kpi-build-figures` (same task of `Taskfile.yml`, `within.sh`), every
  lane story on `kpi/baseline.json` — inferred

