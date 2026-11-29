---
format: aep.planning-md/3
id: story:macos-lanes-within-budget
kind: story
status: draft
title: The macOS test lanes kill a test at 60 s and end within 120 s
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
revision: 1
---
# The macOS test lanes kill a test at 60 s and end within 120 s

## Outcome

The test step of the required `macOS` job runs under the bounds every other test lane of this
repository has: cargo-nextest kills a test at 60 s (`.config/nextest.toml:3`, `slow-timeout = {
period = "30s", terminate-after = 2 }`), the run after its `--no-run` build ends within 120 s
(`scripts/within.sh 120`), and the job prints its ten slowest tests. It runs the same tests the four
`cargo test` lines run today (`.github/workflows/ci.yml:265-272`).

Lines are read at 0ee48e922 (`wave/47`).

## Why

The owner, 2026-11-29: "make sure we have kpis on our spec where it makes sense ... Then make sure
we never go below it - not only runtime, also CI, build-time, etc". Epic D3: budget defects found by
the measurement come first.

Measured over the last 20 `main` runs (inventory 2026-11-29): the `macOS` job took 278 s median,
177 s min, 1738 s max; 2 of the 4 red `main` runs were `macOS`. Its lanes are plain `cargo test`
with no per-test kill and no step bound, so a hung test holds the job until its 45-minute timeout
(`ci.yml:234`). The repository rule (`~/beyond10x/AGENTS.md` § Tests stay fast) requires the 60 s
kill and the 120 s step for every test step. In run `46285178249` the lanes took 126 s, of which
35.18 s was the test build.

## Decisions

- D1 (default A): A, a nextest profile `macos` in `.config/nextest.toml` holds the selection of the
  four lines as a `default-filter` (the 8 packages, `spindle-cli` `admit::`, `conform::`, `run::`,
  `replay::`, `spindle-qemu` and `spindle-firecracker` `off_linux::`) and inherits the default
  profile `slow-timeout`; a task `check:macos` in `Taskfile.yml` builds with `--no-run`, defers
  `test:slowest` with `NEXTEST_PROFILE=macos` and runs `sh scripts/within.sh 120 cargo nextest run
  --locked --profile macos`, as `check:postgres:run` does (`Taskfile.yml:201-219`). The job installs
  go-task and cargo-nextest for macOS, each pinned by version and sha256 like the Gate
  (`ci.yml:56-83`). B: the filter and `within.sh` written into `ci.yml` directly, no go-task on
  macOS.
- D2 (default A): A, cargo-nextest keeps one version across jobs and the pin check of
  `scripts/gate-scripts.adversary-test.sh:168-175` allows one digest per archive name (the
  x86_64-linux archive and the macOS archive), not one digest in the file. B: the macOS job builds
  cargo-nextest from source with `cargo install --locked --version`.
- D3: the slow-timeout stays the one of the default profile; `[profile.macos]` sets no
  `slow-timeout` of its own.

## Acceptance

The macOS job runs its test lanes under nextest with the 60 s kill, ends the run within 120 s, and stub cases fail a lane without either bound.

- `.config/nextest.toml` has `[profile.macos]` with a `default-filter` and no `slow-timeout`; on
  Linux `cargo nextest list --profile macos --workspace` lists tests of the 8 packages and only the
  named modules of `spindle-cli`, `spindle-qemu` and `spindle-firecracker`.
- The `macOS` job runs `task check:macos` in place of the four `cargo test` lines; its first green
  run on the pull request logs `within: <s> of 120 s`, and the report names that time beside the
  126 s of run `46285178249`.
- The tests the job runs on that green run are counted from its log and reported beside the number
  the four `cargo test` lines passed in the last run before the change; a difference is named test
  by test.
- `scripts/gate-scripts.adversary-test.sh` gains cases, each with a stub copy of `ci.yml`,
  `Taskfile.yml` or `.config/nextest.toml` that fails and one that passes: the macOS job runs
  `cargo test`; `check:macos` runs nextest outside `within.sh 120`; it runs without a `--no-run`
  build first; `[profile.macos]` sets a `slow-timeout`; the macOS job does not install
  cargo-nextest before `task check:macos`; the macOS archive digest differs between two pins of the
  same archive. `task check:changed_paths_are_classified` runs them, each under 1 s.
- `task check` passes on Linux with the changed scripts, and its test step stays within 120 s.
- No test added here runs longer than 60 s; none is a Rust test.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `.github/workflows/ci.yml`: macOS job `:231-272`, its test step `:265-272`; new install steps for
  go-task and cargo-nextest as in the Gate `:56-83` — cited
- `.config/nextest.toml`: new `[profile.macos]` beside `[profile.postgres]` — cited
- `Taskfile.yml`: new task `check:macos` modelled on `check:postgres:run` `:201-219` and
  `test:slowest` `:84-89` — cited
- `scripts/gate-scripts.adversary-test.sh`: the nextest pin checks `:163-181` and new macOS cases —
  cited
- `CHANGELOG.md`: one entry — inferred
- Not touched: `kpi/`, `crates/` — inferred
- Would collide with: `story:kpi-ci-job-figures` (edits the macOS job of `ci.yml`), any change to
  the nextest pin of `ci.yml` — cited

