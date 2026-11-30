---
format: aep.planning-md/3
id: story:kpi-build-figures
kind: story
status: implemented
title: The Gate test build and the dependency graph do not grow unnoticed
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
- depends_on: story:kpi-test-figures
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: Cargo.lock
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-kpi/Cargo.toml
- confidence: cited
  path: crates/spindle-kpi/src/main.rs
- confidence: cited
  path: crates/spindle-kpi/src/measure.rs
- confidence: inferred
  path: crates/spindle-kpi/src/measure/lock.rs
- confidence: inferred
  path: crates/spindle-kpi/tests/samples
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/adversary_w52_u1.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/main.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/measure.rs
- confidence: cited
  path: ess/kpi/build.json
- confidence: cited
  path: kpi/baseline/build.json
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: cited
  path: scripts/within.sh
revision: 17
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T08:39:45Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"review_outcome":23}}}
- {from: "proposed", to: "active", at: "2026-11-30T08:39:45Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"review_outcome":23}}}
- {from: "active", to: "implemented", at: "2026-11-30T11:27:10Z", actor: "human:operator", revision: 17, decided_on: {"recorded":{"test_result":2,"review_outcome":24}}}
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

Lines are re-read at 8b0a42925 (`wave/51`, after `story:kpi-test-figures` and wave 50), where `story:kpi-test-figures`, `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are merged or implemented.

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Measured (inventory § 2.2,
§ 2.4): the Gate test build, warm cache, 116.5 s median, 106 s min, 168 s max over 20 `main` runs,
the largest single command of the Gate, with no bound of its own; `Cargo.lock` 334 packages, 14
names with two versions (base64, bit-vec, block-buffer, const-oid, cpufeatures, crypto-common,
digest, fallible-iterator, getrandom, r-efi, sha2, syn, wasi, windows-sys).

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: all three in the Gate — cited (`Taskfile.yml:524-525`, where `check:kpi` defaults to JOB `gate` and LANES `runtime,test,build`; no ess/1
  document declares it)

## Decisions

- D1 (default A; revision 5 at 8b0a42925): A, the build runs as `rm -f
  target/kpi/within/build.gate.test_build_ms && WITHIN_RECORD=target/kpi/within/build.gate.test_build_ms
  sh scripts/within.sh 600 cargo nextest run --workspace --locked --no-run` inside
  `check:the_tests_pass_within_the_budget` (`Taskfile.yml:93-105`, the `--no-run` line `:98`),
  then `spindle-kpi record build.gate.test_build_ms --from-file` of that file. The override on
  this one command is required: the task-wide `WITHIN_RECORD` of `:95-96` names the test step's
  file, which `:102` removes before the test run, so without it the build time would be lost.
  600 s is the limit the build pool already puts on one job (the workspace rules § A job in the
  pool ends within 10 minutes), so the bound adds no new failure on the workstation. B: a
  record-only mode of `within.sh` without a bound.
- D2 (plan critics round 1, scope): no compile-unit figure. Revision 1 counted the nodes of
  `resolve` in `cargo metadata`, which is the resolved package graph and repeats
  `build.lock.packages` within a few platform-filtered packages; a count of compile units proper
  needs `cargo build --unit-graph`, which is unstable. A departure from the epic's "compile units",
  recorded here and in the epic's amended Outcome; the build cost the units stood for is held by
  `build.gate.test_build_ms`.
- D3 (replaces the band of revision 1, round 1 decision 6): `build.gate.test_build_ms` is seeded
  with `task kpi:seed` from the `--no-run` build time of the last 20 `main` Gate runs, read from
  their logs through `gh` when this story is implemented (`story:kpi-ratchet-check` D7); the
  inventory's 116.5 / 106 / 168 s (45 %) is the expected order. `seed` refuses a band wider
  than the catalogue's 45 % without `AUTHORIZED_BY` (since `story:kpi-test-figures`); a wider
  spread is taken only with a decision id named in the report.
- D4: a dependency bump that adds a package or a second version is a worse value, taken with
  `AUTHORIZED_BY`; one that removes one is an improvement taken in the same change.
- D5: one reader, `spindle-kpi measure lock <Cargo.lock> --packages <id> --duplicates <id>`,
  records both counts, in the flag form of the landed `measure nextest-list` and `measure junit`
  (`crates/spindle-kpi/src/main.rs:94-114`), run by a task `kpi:measure:build` that joins `check`
  before `check:kpi` (`Taskfile.yml:46`). Its sample locks sit in
  `crates/spindle-kpi/tests/samples/` and its cases in `crates/spindle-kpi/tests/spindle-kpi/measure.rs`.
  The tests this story adds raise the exact `test.workspace.tests` (band 0), so they are taken
  into `kpi/baseline/test.json` in the same change, or `check:kpi` fails improved-not-taken.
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
  once. `story:kpi-docs-figures` runs beside this story in wave 52 and edits lines 74-75 of the same
  table, 14 lines below line 59 with lines 62-73 of other lanes between, so the two hunks merge
  without a conflict; the merge into the wave runs `check:kpi-catalogue-adversary` after both.

## Acceptance

The Gate test-build time, the lock packages and the duplicate versions are recorded by the Gate, valued in the build baseline and held by `task check:kpi`.

- `spindle-kpi measure lock` has red and green cases in `crates/spindle-kpi/tests/spindle-kpi/` on
  small committed inputs: package count, duplicate names (a name with three versions counts once),
  a malformed file refused; each under 60 s.
- After `task check`, `target/kpi/measured/` holds `build.gate.test_build_ms` and
  `test.workspace.step_ms`, each read from its own `WITHIN_RECORD` file (D1);
  a case in `check:within_fails_over_its_bound` (`Taskfile.yml:76-86`) fails on a copy of
  `Taskfile.yml` whose `--no-run` line has no override.
- `kpi/baseline/build.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_build.Figure`, the sampled one with its `spread` and the run ids of D3, whose band
  `ess/kpi/build.json` holds; `task check:kpi` holds the lane (no "not held" line for `build`).
- After the seed, line 59 of the table in `scripts/kpi-catalogue.adversary-test.sh` carries the
  tolerance `ess/kpi/build.json` holds and `task check:kpi-catalogue-adversary` passes.
- After `task check`, `target/kpi/measured/` holds the three figures of this commit; on this tree
  `build.lock.packages` and `build.lock.duplicates` equal the counts `Cargo.lock` holds at the
  change (336 and 14 at 8b0a42925, unless the lock moves).
- The Gate of the pull request compares `build.gate.test_build_ms`; its value is reported beside
  the 116.5 s median.
- With a scratch change that adds a dependency with a second version of `syn` or another duplicate,
  `task check:kpi` fails with `kpi: worse build.lock.duplicates`, shown in the report and not
  committed.
- The Gate test step stays within 120 s; the time `kpi:measure:build` adds to `task check` is
  reported.

## Scope

Derived 2026-11-30 by `story-scoper` at 8b0a42925 (`wave/51`, after `story:kpi-test-figures` and
wave 50 merged). Every line is **cited** (read from the story or the tree) or **inferred** (a
reading that could be wrong).

- **Primary surface:** `Taskfile.yml` and `crates/spindle-kpi` — cited
- **Files:** `Taskfile.yml` `check:the_tests_pass_within_the_budget` `:93-105` (the `--no-run`
  line `:98`, under the task-wide `WITHIN_RECORD` of `:95-96`), `check` `:12-46` (a new
  `kpi:measure:build` before `check:kpi` `:46`) — cited
- **Files:** `crates/spindle-kpi/src/main.rs` `Report` `:94-114` and `measure()` `:117-156` (a
  `Lock` variant), `crates/spindle-kpi/src/measure.rs:7-8` (`pub mod lock`) — cited
- **Files:** `crates/spindle-kpi/src/measure/lock.rs` (new) — inferred, named after
  `measure/nextest.rs` and `measure/junit.rs`
- **Files:** `crates/spindle-kpi/tests/spindle-kpi/measure.rs` (the red and green cases) — cited;
  `crates/spindle-kpi/tests/samples/` (a small committed lock and a malformed one) — inferred
- **Files:** `kpi/baseline/build.json` (new), `ess/kpi/build.json` (the band of
  `build.gate.test_build_ms`, `percent: 45`, rewritten by `kpi:seed`) — cited
- **Files:** `scripts/kpi-catalogue.adversary-test.sh:59` (`p45` to the seeded tolerance; `:60-61`
  unchanged; `:56-58` already edited by `story:kpi-test-figures`) — cited
- **Files:** `kpi/baseline/test.json` (`test.workspace.tests` taken, D5) — cited
- **Also likely:** `crates/spindle-kpi/Cargo.toml` and `Cargo.lock` (`toml.workspace = true`,
  already in the workspace and the lock) if the reader parses TOML rather than lines — inferred;
  `CHANGELOG.md` one line — inferred
- **Symbols:** `Report`, `measure`, `spindle_kpi::measure`, `record::record_in` — cited
- **Documents:** none beyond `CHANGELOG.md`
- **Not touched (D6):** the ESS sources, `ess/domains/kpi-build.yaml` and the generated
  projections — inferred
- **Confidence:** high — the story names the task, the table line and the catalogue, and the
  landed `measure` subcommand fixes where the reader goes
- **Would collide with:** any unit editing `Taskfile.yml`'s `check` list or test task,
  `crates/spindle-kpi/src/main.rs` `Report`, `crates/spindle-kpi/tests/spindle-kpi/`,
  `kpi/baseline/test.json` (any change that adds tests takes `test.workspace.tests`), the table of
  `scripts/kpi-catalogue.adversary-test.sh`, or `Cargo.lock` — inferred
- **Safety fact:** the readers of the test task in `scripts/gate-scripts.adversary-test.sh`
  (`:255`, `:263`, `:279`, `:297`) skip lines holding `--no-run`, and `scripts/wasm-cache-key.sh:125`
  reads only `within.sh 120`, so a `within.sh 600 cargo nextest run … --no-run` line trips neither —
  step 2, unproven

## Delivered

Wave 52, unit U1, merged into wave/52 at 1949b07c3 (unit b9ad58dfe, adversary merge 7f2235444 of ac6ef245c, round 2 469fd8d68). The `--no-run` build of `check:the_tests_pass_within_the_budget` runs as `rm -f` of its own record file, then `WITHIN_RECORD=target/kpi/within/build.gate.test_build_ms sh scripts/within.sh none cargo nextest run --workspace --locked --no-run`, and `spindle-kpi record build.gate.test_build_ms --from-file` follows on the next line. `spindle-kpi measure lock` reads `Cargo.lock` as TOML and records the package count and the count of names listed more than once (another version or another source); `task kpi:measure:build` runs it in `check`, before the test step. `kpi/baseline/build.json` holds the lock's 336 packages and 14 duplicates exactly and the test-build time at 122744 ms, a band of 39 %, seeded from 20 `main` Gate runs (46239153902 to 46380809662; min 109648, max 170358).

The adversary found no red case and wrote five green ones: one version from a registry and from git is held twice, lock formats 1, 3 and 4 count alike, an empty lock is refused and records nothing, a lock that gains a second version fails `check` as worse, and the record line follows the `--no-run` line that starts with `rm -f`. Two of them fail on mutants of `crates/spindle-kpi/src/measure/lock.rs` that pass the unit's own cases. It found that `within.sh 600` counted the wait in the build pool's queue against the bound, which the pool's 10-minute limit does not.

Changed from the plan, during the wave:

- D1 took option B in round 2: `scripts/within.sh` gained the bound `none`, which times the command, writes `WITHIN_RECORD` and fails only on the command's own exit status. The pool's 10-minute limit bounds the build locally and the job's `timeout-minutes` on CI. `check:within_fails_over_its_bound` holds the new bound; `''`, `-1` and `1.5` are still refused.
- The output line, the `--duplicates` help and `measured_by` in `ess/kpi/build.json` say "names listed more than once (another version or another source)", as the code counts.
- The test count was taken after the adversary's cases: 2756; the gate on the merged wave counted 2756.
