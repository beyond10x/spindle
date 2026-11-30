---
format: aep.planning-md/3
id: story:kpi-ratchet-check
kind: story
status: implemented
title: task check:kpi holds every measured figure against the committed baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-catalogue-specified
- depends_on: story:macos-lanes-within-budget
scope:
- confidence: cited
  path: .github/workflows/ci.yml
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: inferred
  path: Cargo.lock
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-kpi
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T19:52:04Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T19:52:04Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-30T01:33:23Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# task check:kpi holds every measured figure against the committed baseline

## Outcome

A Rust program, `spindle-kpi` in a new small crate `crates/spindle-kpi` (a library and one binary),
is the one writer of measurements and the one judge of them. Every lane of `epic:kpi-ratchet`
records through it; no lane writes measurement JSON itself and no shell script writes a
measurement file.

- `spindle-kpi record <id> <value>` (also `--from-file <file>`, a file holding one integer, and
  `--bytes-of <path>...`, the bytes of the files, a directory summed) writes one measurement
  `target/kpi/measured/<id>.json` (`spindle.kpi.Measurement`: the figure, its value, the commit
  `git rev-parse HEAD`, and the CI run id from `GITHUB_RUN_ID` when set), by a write to a temporary
  file and a rename, so two processes recording two figures never meet. It refuses an id that no
  lane enum holds. The library function `spindle_kpi::record` does the same for a Rust test.
- `spindle-kpi check --job <job> --lane <lane>[,<lane>...] --against <rev>` reads, for each lane,
  the variants of `spindle.kpi_<lane>.Figure` from the generated schema, the catalogue
  `ess/kpi/<lane>.json` and the baseline `kpi/baseline/<lane>.json` (`story:kpi-catalogue-specified`
  D2, D6), holds only the figures of the given job and lanes, and exits 1 naming each violation. A
  lane whose baseline file does not exist yet is printed as not held and is not checked: the
  catalogue story declares every lane's figures before the lane story that measures them sets a
  baseline (`story:kpi-catalogue-specified` D2, option B). It
  ports the four rules of `website/ux/core/ratchet.ts:40-70`, the one ratchet in the tree, which
  runs nowhere today (`AGENTS.md:47`, not in `task check`), and adds two:
  - `worse`: a value worse than its baseline beyond its tolerance, in the direction of `better`;
  - `improved-not-taken`: a value better than its baseline that is not taken into the baseline in
    the same change (an exact figure: any improvement; a sampled figure: one past the lower edge of
    its band, as `BAND_KEYS` in `ratchet.ts:35-38`);
  - `missing`: a figure of the job and lanes with no measurement, or a measurement whose id no lane
    enum holds;
  - `baseline-worse-without-decision`: a baseline value worse than on the compared revision, or a
    tolerance wider, without `authorized_by` on the baseline entry;
  - `stale`: a measurement of another commit than the one expected (`HEAD`, or `--commit <sha>`
    when given, D9), or on CI of another run than `GITHUB_RUN_ID`; a stale measurement is reported
    as `stale` only and is not compared;
  - `unmatched`, for a lane with a baseline file: a lane enum variant without a catalogue entry or a
    baseline entry, a catalogue or baseline entry whose id the lane enum does not hold, or a
    catalogue entry whose `lane` is not the file's lane.
- `task check:kpi` runs `check` with `JOB` (default `gate`) and `LANES` (default
  `runtime,test,build`, the lanes the Gate measures inside `task check`), so no lane story edits
  that call. `task check` (`Taskfile.yml:12-44`) removes `target/kpi/measured/` first and runs
  `check:kpi` last, after `check:the_tests_pass_within_the_budget` (`:44`).
- `task kpi:take` writes measured exact values into the baseline (`ratchet.ts:72-105`): a better
  value replaces the old one; a worse one only with `AUTHORIZED_BY=<id>`, which it records; a
  lane's baseline file is created when absent. It refuses a stale measurement as `check` does.
- `check` and `take` read `target/kpi/measured/` unless `--measured <dir>` names another
  directory, and expect the commit `HEAD` unless `--commit <sha>` names another; the tasks pass
  `MEASURED` and `COMMIT` (D9).
- `task kpi:seed FIGURE=<id> RUNS=<file>` sets a sampled figure from a file of `<run-id> <value>`
  lines: the median as its value and the spread in `kpi/baseline/<lane>.json`, the band of
  `story:kpi-catalogue-specified` D5 as its `percent` in `ess/kpi/<lane>.json`; a worse median or a
  wider band only with `AUTHORIZED_BY=<id>`.

Lines are read again at a6657c3fa (`wave/48`), after plan critics round 1 of wave 48; they were
read at fca2e6444 before. Changed since: `AGENTS.md:46` is now `:47`, `task check` runs to `:44`,
the macOS job of `ci.yml` is now `:231-296`, and the `Taskfile.yml:91-96` of the domain relations
is replaced.

## Why

The owner, 2026-11-29: "Then make sure we never go below it" (`epic/kpi-ratchet.md:57-58`). The
epic: "One program, `spindle-kpi`, records every measurement (with its commit, and its run on CI)
and checks them" (`.engineering/planning/epic/kpi-ratchet.md:29`), and "It runs inside the jobs CI
already requires (Gate, macOS, Build documentation) and in `task check`; no required check,
ruleset or policy changes" (`:36-37`). Plan critics round 1: no writer was defined, so each
lane invented one (design, blocker); a job's check step saw figures another step of the same job
writes later (design, blocker); a measurement left by an earlier run read like a fresh one
(acceptance).

## Domain relations

- lane enum variant → catalogue entry and baseline entry, one-to-one by id each — inferable
  (inferred from `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- baseline entry → decision (`authorized_by`), many-to-zero-or-one, a reference only — inferable
  (inferred from `website/ux/core/ratchet.ts:7-11,63-66`; no ess/1 document declares it)
- measurement → figure, many-to-one by id, and → commit, many-to-one — inferable (inferred from
  `website/ux/core/ratchet.ts:19,42-57`; no ess/1 document declares it)
- figure → job, many-to-one: `check --job <job>` holds only the figures of that job — inferable
  (inferred from the jobs that run the gate tasks: `ci.yml:129-131` `task check`, `:227-229`
  `task check:postgres`, `:294-296` `task check:macos`, `pages.yml:41-44`; no ess/1 document
  declares it)

## Decisions

- D1 (default A): A, a new workspace crate `crates/spindle-kpi`, a library and a binary
  `spindle-kpi`, depending on `spindle-kpi-api` (generated by `story:kpi-catalogue-specified`),
  `serde_json`, `clap` and `anyhow` only, so the macOS, Build documentation and release jobs build
  it without `spindle-cli`. B: a subcommand of `spindle-docs`, which depends on `spindle-cli`
  (`crates/spindle-docs/Cargo.toml`). No Python, no TypeScript (the workspace rules § No Python
  for permanent tools).
- D2: the compared revision is `--against <rev>`: the task passes `main`, then `origin/main` when
  `main` is absent, as `website/ux/cli/ratchet.ts:32` does; every check step on CI passes `HEAD^1`,
  which a checkout with `fetch-depth: 2` holds (`ci.yml:27`, `:239`, `pages.yml:25`): the tip of
  the base branch on a pull request, the previous commit on a push to `main`. `task check:kpi`
  passes `KPI_AGAINST` when it is set; `ci.yml`'s workflow `env:` (`:15-16`) sets `KPI_AGAINST:
  HEAD^1`, so the Gate's `task check` and the PostgreSQL job's `task check:postgres` both name
  their base, which their checkouts hold (`fetch-depth: 2`, `ci.yml:27`, `:145`). The release
  workflow passes the previous release tag (`story:kpi-release-artefact-figures` D3). A revision
  without the lane's baseline file skips the rule for that lane and prints one line
  (`ratchet.ts:40`); `--against none` skips it.
- D3 (default A): A, a sampled figure is compared only when `GITHUB_ACTIONS=true`, where its band
  was measured; elsewhere it is printed as not compared and is not `missing`. Exact figures are
  compared everywhere. B: sampled figures compared everywhere, the workstation pool against bands
  of GitHub runners.
- D4: the band of a figure is the wider of `percent` of the baseline value (rounded up to a whole
  unit) and `absolute`, as `ratchet.specification.Tolerance` says.
- D5: `take` writes exact figures only; a sampled figure is written by `seed` (D7). Plan critics
  round 1 (scope, outside its lane): a sampled figure past its lower edge had no path but a hand
  edit; `seed` is that path.
- D6 (replaces "a figure measured twice is an error"): a measurement is one file per id, so two
  producers of one run cannot write one file; a second `record` of the same id replaces the first,
  and `task check` starts from an empty `target/kpi/measured/`. A file another commit or run left
  (a restored CI cache, a workstation tree after a commit) is `stale`.
- D7: the runs a sampled figure is seeded from are read through `gh` (`gh run list`, the jobs API
  step times, `gh run view --log`) by the implementor of the lane story when it is implemented,
  into an uncommitted file; no test and no task calls `gh` or the network. The `spread` names the
  first and last run id, so the seed can be read again.
- D8: the lane filter is a list, so the Gate's `task check` holds `runtime,test,build`, the
  PostgreSQL job `test` with `--job postgres`, and the last step of a job its `ci` figure alone
  (`story:kpi-ci-job-figures`); a lane with no baseline file yet holds nothing and passes.
- D9 (plan critics round 2, design): measurements a CI run recorded are taken or checked on the
  workstation from the run's uploaded artifact (`gh run download`, at implementation time, never in
  a test), with `--measured <dir> --commit <sha>`: the commit is the one the run checked out (a
  pull request's merge commit), so `stale` compares against it and not against the local `HEAD`;
  the run-id comparison applies only where `GITHUB_RUN_ID` is set.

## Acceptance

Two statements, each with its own cases:

1. `spindle-kpi check` exits 1 on each of the six rules and 0 otherwise, each rule shown by a red
   and a green case; `task check` removes `target/kpi/measured/` first and runs `check:kpi` last
   (`task_check_removes_measurements_first_and_checks_last`).
2. `spindle-kpi record` (and `spindle_kpi::record`) is the one way a measurement is written: no
   file outside `crates/spindle-kpi` writes under `target/kpi/measured/`
   (`no_measurement_is_written_outside_spindle_kpi`).

Each case is in `crates/spindle-kpi/tests/spindle-kpi/` (one integration test binary, `main.rs`
with modules), on a temporary directory with a stub lane schema, catalogue and baseline, each under
60 s and without network:

- `equal_values_pass` (green) for a lower-better and a higher-better figure.
- `worse_beyond_the_band_fails_and_within_it_passes`: lower-better and higher-better, by
  `percent` and by `absolute`, and the wider of both when both are set.
- `an_improvement_not_taken_fails`: an exact figure one unit better fails; a sampled figure inside
  its band passes and one past its lower edge fails.
- `a_missing_figure_fails_on_either_side`: a figure of the job and lane with no measurement, a
  measurement whose id no lane enum holds; a figure of another job, and one of a lane not given,
  with no measurement pass.
- `a_baseline_worse_than_the_compared_revision_needs_authorized_by`: in a temporary git repository,
  a worse value and a wider tolerance each fail without `authorized_by` and pass with it; a revision
  without the lane's baseline file passes with the printed line.
- `a_measurement_of_another_commit_is_stale`: in a temporary git repository, a measurement recorded
  at the previous commit fails `stale` after a new commit, and one recorded at `HEAD` passes; with
  `GITHUB_RUN_ID` set, one of another run id fails and one of the same passes; a stale measurement
  far worse than its baseline is reported as `stale` and not as `worse`.
- `measurements_of_another_commit_are_taken_with_commit`: a directory of measurements recorded at
  another commit, given with `--measured <dir> --commit <that commit>`, is checked and taken; the
  same directory without `--commit` fails `stale` in `check` and is refused by `take`; `take` on a
  lane without a baseline file creates it.
- `a_lane_that_does_not_match_its_enum_fails`: a variant without a catalogue entry, a variant
  without a baseline entry, a catalogue entry and a baseline entry with an id the enum does not
  hold, and a catalogue entry of another lane each fail `unmatched`; a lane whose three agree
  passes; a lane with variants and catalogue entries and no baseline file passes with the printed
  "not held" line, and its figures are not `missing`.
- `record_writes_one_file_per_figure`: `record` with a value, `--from-file` and `--bytes-of` (one
  file, a directory summed) writes a file that parses as `Measurement` with the commit; an unknown
  id, a file that holds no integer and a missing path exit 2 and write nothing.
- `take_writes_improvements_and_a_worse_value_only_with_authorized_by` (ports
  `website/ux/core/ratchet.test.ts:41`), and `seed_sets_median_spread_and_band` on five stub runs
  (a wider band without `AUTHORIZED_BY` refused).
- `no_measurement_is_written_outside_spindle_kpi` (statement 2): reads, from the workspace root,
  `Taskfile.yml`, every file under `scripts/` and `.github/workflows/`, and every `*.rs`, `*.ts`
  and `*.sh` file outside `crates/spindle-kpi`, `target/` and `node_modules/`, and fails naming the
  file and line of each writer aimed at `target/kpi/measured`: a redirect `>` or `>>`, `tee`, `cp`
  or `mv` with that path as the target, or `fs::write`, `File::create` or `std::fs::create_dir`
  on it. A line that only mentions the path is not a writer. It passes on this tree. Green case:
  a temporary directory holding a task with `MEASURED: '{{.MEASURED | default
  "target/kpi/measured"}}'` and a workflow step uploading `path: target/kpi/measured/` passes.
  Red case: a temporary directory holding a script with `echo 1 > target/kpi/measured/x.json`
  fails naming that file and line.
- `task_check_removes_measurements_first_and_checks_last` (statement 1): reads `Taskfile.yml`
  and asserts that the first command of the task `check` removes `target/kpi/measured/` and its
  last command is `task: check:kpi`.
- `a_sampled_figure_off_ci_is_not_compared`: without `GITHUB_ACTIONS` a sampled figure far outside
  its band passes with the printed line; with it, it fails.
- A baseline that does not parse as `KpiBaseline`, or a baseline entry with a spread whose
  `min <= median <= max` does not hold, is refused with exit 2.
- Every violation is printed as `kpi: <rule> <id>: <detail>`, then one summary line; the exit
  status is 1 with a violation and 0 without.
- `task check:kpi` passes on this tree (six lanes declared, no baseline file yet); `task check` removes
  `target/kpi/measured/` as its first command and runs `check:kpi` last; `cargo clippy --workspace
  --all-targets -- -D warnings` passes.
- The test step of `task check` stays within 120 s; the report names the time of the new test
  binary.

## Scope

Lines read at a6657c3fa (`wave/48`). Every line is **cited** or **inferred**.

- `crates/spindle-kpi/` (new): `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/rules.rs`,
  `src/record.rs`, `tests/spindle-kpi/main.rs` and modules — inferred
- Ported from: `website/ux/core/ratchet.ts:28-105`, `website/ux/cli/ratchet.ts:29-60`,
  `website/ux/core/ratchet.test.ts:16-52` — cited; the TypeScript files stay as they are
- `Taskfile.yml`: tasks `check:kpi`, `kpi:take`, `kpi:seed`; `check` `:12-44` gains the removal of
  `target/kpi/measured/` first and `check:kpi` last, after
  `check:the_tests_pass_within_the_budget` `:44` — cited
- `.github/workflows/ci.yml`: the workflow `env:` `:15-16` sets `KPI_AGAINST` (D2) — cited
- `Cargo.lock`: the new member — inferred
- `AGENTS.md`: a new `crates/spindle-kpi/` row after the `crates/spindle-kpi-api/` row (`:42`),
  on `record`, `check:kpi`, `kpi:take` and `kpi:seed`; no edit to another row — cited;
  `CHANGELOG.md` one line, not a scope entry — inferred
- Would collide with: `story:macos-lanes-within-budget` on `.github/workflows/ci.yml` (it edits the
  macOS job, now `:231-296` as wave 47 left it, this story the workflow `env:` `:15-16`; ordered
  by a `depends_on` edge) and on `Taskfile.yml` (ordered through the same edge);
  `story:kpi-catalogue-specified` on `Taskfile.yml` and `crates/spindle-kpi-api` (ordered);
  `story:kpi-test-figures` and `story:kpi-build-figures` on `crates/spindle-kpi/` and
  `Taskfile.yml`, `story:kpi-runtime-figures` on `Cargo.lock` (all three ordered after this story)
  — cited

Shared in wave 48, beside `story:run-component-answers-external-causes` and
`story:deploy-launches-any-model`:

- `AGENTS.md`: the external-causes story edits the `crates/spindle-cli/` row (`:40`); this story
  adds a new `crates/spindle-kpi/` row after the `crates/spindle-kpi-api/` row (`:42`) and edits
  no existing row. Separate hunks.
- `CHANGELOG.md`: one entry from each of the three stories, under `## [Unreleased]`.
- `Cargo.lock`: only this story changes it (the new member; the workspace takes `crates/*`).
- `Taskfile.yml`, `.github/workflows/ci.yml`, `crates/spindle-kpi/`: this story alone in wave 48.
- Merge order: `story:run-component-answers-external-causes`, then
  `story:deploy-launches-any-model`, then this story, last.

## Delivered

Wave 48, unit U3, merged into wave/48 at 0054a0e07 (unit 507f45a59, adversary merge 1f5715233 of 4d43dddc0, round 2 b332e9753). The adversary's red cases: deleting a lane's baseline file switched off its rules with exit 0; flipping `better` turned a worse baseline into a better one; an `authorized_by` carried from the compared revision excused a further worsening; a value at the edge of i64 panicked; the writer scan missed a call split over lines and `cp -t` / `mv --target-directory=`.

Changed from the plan, during the wave:

- A loosening against the compared revision (a worse value, a wider band, a flipped `better`, an exact figure made sampled, a deleted baseline file) needs an `authorized_by` the compared entry does not already carry.
- `worse_by`, `band`, `seed`'s median and spread compute in i128; `record --bytes-of` refuses an overflowing sum with exit 2.
- The writer scan reads statements (a call joined to its closing parenthesis, a shell line joined across `\`), and takes a target directory from `-t`, a cluster ending in `t` and `--target-directory` for `cp`, `mv`, `install` and `ln`. A path built in a variable is still not found.
- A figure removed from the enum, the catalogue and the baseline together is not flagged: no entry is left to carry a decision.
- `src/baseline.rs` holds `take` and `seed`; `spindle-kpi-api` is used with `default-features = false`, so `serde_json/arbitrary_precision` stays off the workspace; `check` exits 2 when `--against` does not resolve; CI sets `KPI_AGAINST: HEAD^1`.
- `seed` takes the mean of the two middle runs, rounded half up, for an even count; it refuses a wider band without `AUTHORIZED_BY` only once the figure has a baseline entry.
