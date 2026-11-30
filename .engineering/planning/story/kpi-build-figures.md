---
format: aep.planning-md/3
id: story:kpi-build-figures
kind: story
status: draft
title: The Gate test build and the dependency graph do not grow unnoticed
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
- depends_on: story:kpi-test-figures
scope:
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-kpi/src/main.rs
- confidence: inferred
  path: crates/spindle-kpi/src/measure/lock.rs
- confidence: inferred
  path: crates/spindle-kpi/tests
- confidence: cited
  path: ess/kpi/build.json
- confidence: cited
  path: kpi/baseline/build.json
- confidence: inferred
  path: kpi/baseline/test.json
revision: 8
---
# The Gate test build and the dependency graph do not grow unnoticed

## Outcome

The Gate records three build figures through `spindle-kpi record` (`story:kpi-ratchet-check`) and
`task check:kpi` holds them:

| figure | kind | better | value from | tolerance |
|---|---|---|---|---|
| `build.gate.test_build_ms` | sampled | lower | the `--no-run` build of `check:the_tests_pass_within_the_budget`, timed by `within.sh` (D1) | from 20 runs (D3) |
| `build.lock.packages` | exact | lower | `[[package]]` entries of `Cargo.lock` | 0 |
| `build.lock.duplicates` | exact | lower | package names with more than one version in `Cargo.lock` | 0 |

All are lane `build`, job `gate`, declared by `story:kpi-catalogue-specified` (variants of
`spindle.kpi_build.Figure`, entries of `ess/kpi/build.json`, D2 option B). This story records them,
adds their values in `kpi/baseline/build.json`, and sets the band of the sampled one in
`ess/kpi/build.json` with `task kpi:seed`. The counts are read by `spindle-kpi`, not by a shell
pipeline.

This story departs from the epic's revision 1, which named "compile units" as a build figure: see
D2; the epic's Outcome is amended to match.

Lines are re-read at 49631a56b (`wave/49` closed), where `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are implemented.

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Measured (inventory § 2.2,
§ 2.4): the Gate test build, warm cache, 116.5 s median, 106 s min, 168 s max over 20 `main` runs,
the largest single command of the Gate, with no bound of its own; `Cargo.lock` 334 packages, 14
names with two versions (base64, bit-vec, block-buffer, const-oid, cpufeatures, crypto-common,
digest, fallible-iterator, getrandom, r-efi, sha2, syn, wasi, windows-sys).

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: all three in the Gate — inferable (inferred from `Taskfile.yml:91-96`; no ess/1
  document declares it)

## Decisions

- D1 (default A): A, the build runs as `sh scripts/within.sh 600 cargo nextest run --workspace
  --locked --no-run` with `WITHIN_RECORD` (`story:kpi-test-figures` D1), then `spindle-kpi record
  build.gate.test_build_ms --from-file`; 600 s is the limit the build pool already puts on one job
  (the workspace rules § A job in the pool ends within 10 minutes), so the bound adds no new
  failure on the workstation. B: a record-only mode of `within.sh` without a bound.
- D2 (plan critics round 1, scope): no compile-unit figure. Revision 1 counted the nodes of
  `resolve` in `cargo metadata`, which is the resolved package graph and repeats
  `build.lock.packages` within a few platform-filtered packages; a count of compile units proper
  needs `cargo build --unit-graph`, which is unstable. A departure from the epic's "compile units",
  recorded here and in the epic's amended Outcome; the build cost the units stood for is held by
  `build.gate.test_build_ms`.
- D3 (replaces the band of revision 1, round 1 decision 6): `build.gate.test_build_ms` is seeded
  with `task kpi:seed` from the `--no-run` build time of the last 20 `main` Gate runs, read from
  their logs through `gh` when this story is implemented (`story:kpi-ratchet-check` D7); the
  inventory's 116.5 / 106 / 168 s (45 %) is the expected order.
- D4: a dependency bump that adds a package or a second version is a worse value, taken with
  `AUTHORIZED_BY`; one that removes one is an improvement taken in the same change.
- D5: one reader, `spindle-kpi measure lock <Cargo.lock>`, records both counts, run by a task
  `kpi:measure:build` that joins `check` before `check:kpi`. The tests this story adds change
  `test.workspace.tests`, taken into `kpi/baseline/test.json` in the same change.
- D6 (coordinator's decision after round 1, catalogue D2 option B): the three ids and their
  catalogue entries are declared by `story:kpi-catalogue-specified`, without `build.units`; this
  story touches no ESS source and no generated output, and of `ess/` only its own catalogue
  `ess/kpi/build.json`, whose band `kpi:seed` rewrites. A figure id it finds it needs beyond those
  three is added to `ess/domains/kpi-build.yaml` and `ess/kpi/build.json` with a regeneration, and
  to the table of `scripts/kpi-catalogue.adversary-test.sh`, whose count check (`[ "$n" -eq 37 ]`,
  line 91) and per-lane enum comparison (lines 97-101) move with it; the report states it as a
  departure.
- D7 (round 3, coordinator's decision; `story:kpi-test-figures` D9): `check:kpi-catalogue-adversary`
  in `task check` compares `ess/kpi/build.json` with the table in
  `scripts/kpi-catalogue.adversary-test.sh` (compared at line 104). In the same change as the seed,
  this story edits line 59 (`build.gate.test_build_ms` `p45`) to the tolerance `kpi:seed` wrote;
  lines 60-61 (the exact counts, `0`) do not change. Line 58 above it is the test lane's, edited
  earlier by `story:kpi-test-figures` (this story's `depends_on`), so the two hunks do not land at
  once.

## Acceptance

The Gate test-build time, the lock packages and the duplicate versions are recorded by the Gate, valued in the build baseline and held by `task check:kpi`.

- `spindle-kpi measure lock` has red and green cases in `crates/spindle-kpi/tests/spindle-kpi/` on
  small committed inputs: package count, duplicate names (a name with three versions counts once),
  a malformed file refused; each under 60 s.
- `kpi/baseline/build.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_build.Figure`, the sampled one with its `spread` and the run ids of D3, whose band
  `ess/kpi/build.json` holds; `task check:kpi` holds the lane (no "not held" line for `build`).
- After the seed, line 59 of the table in `scripts/kpi-catalogue.adversary-test.sh` carries the
  tolerance `ess/kpi/build.json` holds and `task check:kpi-catalogue-adversary` passes.
- After `task check`, `target/kpi/measured/` holds the three figures of this commit; on this tree
  `build.lock.packages` and `build.lock.duplicates` equal the counts `Cargo.lock` holds at the
  change (336 and 14 at 49631a56b, unless the lock moved).
- The Gate of the pull request compares `build.gate.test_build_ms`; its value is reported beside
  the 116.5 s median.
- With a scratch change that adds a dependency with a second version of `syn` or another duplicate,
  `task check:kpi` fails with `kpi: worse build.lock.duplicates`, shown in the report and not
  committed.
- The Gate test step stays within 120 s; the time `kpi:measure:build` adds to `task check` is
  reported.

## Scope

Lines read at 49631a56b. Every line is **cited** or **inferred**.

- `Taskfile.yml`: `check:the_tests_pass_within_the_budget` `:82-87` (the `--no-run` line `:85`),
  new task `kpi:measure:build`, `check` `:12-46` — cited
- `crates/spindle-kpi/src/main.rs`, `crates/spindle-kpi/src/measure/lock.rs` (new) and its tests —
  inferred
- `kpi/baseline/build.json` (new); `ess/kpi/build.json`, the band (D6) — cited
- `scripts/kpi-catalogue.adversary-test.sh` line 59, the build lane's sampled tolerance (D7),
  after `story:kpi-test-figures` edits lines 56-58 (`depends_on`) — cited
- `kpi/baseline/test.json` (D5) — inferred; `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched (D6): the ESS sources and the generated projections — inferred
- Would collide with: `story:kpi-test-figures` (`Taskfile.yml` `:82-87`, `crates/spindle-kpi/src/`,
  `kpi/baseline/test.json`; ordered before this story); `story:kpi-runtime-figures` on
  `kpi/baseline/test.json`; `story:kpi-catalogue-specified` on `ess/kpi/build.json` (ordered
  before); `story:kpi-ci-job-figures` (ordered after: the Gate wall it seeds includes this story's
  added time) — inferred
