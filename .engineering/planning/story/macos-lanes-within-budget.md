---
format: aep.planning-md/3
id: story:macos-lanes-within-budget
kind: story
status: implemented
title: The macOS test lanes kill a test at 60 s and end within 120 s
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
scope:
- confidence: cited
  path: .config/nextest.toml
- confidence: cited
  path: .github/workflows/ci.yml
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T18:23:05Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T18:23:05Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-29T19:41:33Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# The macOS test lanes kill a test at 60 s and end within 120 s

## Outcome

The test step of the required `macOS` job runs under the bounds every other test lane of this
repository has: cargo-nextest kills a test at 60 s (`.config/nextest.toml:3`, `slow-timeout = {
period = "30s", terminate-after = 2 }`), the run after its `--no-run` build ends within 120 s
(`scripts/within.sh 120`), and the job prints its ten slowest tests. It runs the same tests the four
`cargo test` lines run today (`.github/workflows/ci.yml:265-272`), and the story is not accepted
while the two test sets differ (D4).

Lines are read at fca2e6444 (`wave/47`); outside the planning store the tree equals 0ee48e922.

## Why

The owner, 2026-11-29: "make sure we have kpis on our spec where it makes sense ... Then make sure
we never go below it - not only runtime, also CI, build-time, etc". Epic D3: budget defects found by
the measurement come first.

Measured over the last 20 `main` runs (inventory 2026-11-29): the `macOS` job took 278 s median,
177 s min, 1738 s max; 2 of the 4 red `main` runs were `macOS`. Its lanes are plain `cargo test`
with no per-test kill and no step bound, so a hung test holds the job until its 45-minute timeout
(`ci.yml:234`). The repository rule (the workspace rules § Tests stay fast) requires the 60 s
kill and the 120 s step for every test step. In run `46285178249` the lanes took 126 s, of which
35.18 s was the test build.

## Decisions

- D1 (default A): A, a nextest profile `macos` in `.config/nextest.toml` holds the selection of the
  four lines as a `default-filter` (the 8 packages, `spindle-cli` `admit::`, `conform::`, `run::`,
  `replay::`, `spindle-qemu` and `spindle-firecracker` `off_linux::`) and inherits the default
  profile `slow-timeout`; a task `check:macos` in `Taskfile.yml`, placed after `check:postgres:run`
  (`:201-219`), builds with `--no-run`, defers `test:slowest` with `NEXTEST_PROFILE=macos` and runs
  `sh scripts/within.sh 120 cargo nextest run --locked --profile macos`, as `check:postgres:run`
  does. The job installs go-task and cargo-nextest for macOS, each pinned by version and sha256 like
  the Gate (`ci.yml:56-83`). B: the filter and `within.sh` written into `ci.yml` directly, no go-task
  on macOS.
- D2 (default A): A, cargo-nextest keeps one version across jobs and the pin check of
  `scripts/gate-scripts.adversary-test.sh:167-175` allows one digest per archive name (the
  x86_64-linux archive and the macOS archive), not one digest in the file. B: the macOS job builds
  cargo-nextest from source with `cargo install --locked --version`.
- D3: the slow-timeout stays the one of the default profile; `[profile.macos]` sets no
  `slow-timeout` of its own.
- D4 (plan critics round 1, acceptance): the test set is compared, not reported. The first
  `cargo test` line (`-p` of 8 packages) also runs doctests, which nextest does not run; the fenced
  blocks in those packages are `toml` and `json` (`crates/spindle-capability/src/environment.rs:16-82`,
  `crates/spindle-host/src/world.rs:3-11`, `decisions.rs:18-24`), which rustdoc does not run, so
  their doctest runs count 0 tests. If the log of the last run before the change shows a doctest
  section with more than 0 tests, the job keeps a step `cargo test --locked --doc` for those
  packages after `task check:macos`.
- D5 (plan critics round 1, parallel safety): this story is planned beside
  `story:docs-page-check-cached` and `story:kpi-catalogue-specified`. In
  `scripts/gate-scripts.adversary-test.sh` its cases are a section of their own, `# --- check:macos
  and CI's macOS job`, after the PostgreSQL section (`:161-219`) and before the Firecracker section
  (`:221`), plus the pin check `:167-175`; `story:docs-page-check-cached` adds its section at the end
  of the file, before the summary (`:325-330`). In `Taskfile.yml` it adds one task after
  `check:postgres:run` and edits nothing else; `story:kpi-catalogue-specified` edits `:7`, `:11-41`
  and `:336-383`.

## Acceptance

The macOS job runs its test lanes under nextest with the 60 s kill, ends the run within 120 s, runs the same tests as before, and stub cases fail a lane without either bound.

- `.config/nextest.toml` has `[profile.macos]` with a `default-filter` and no `slow-timeout`; on
  Linux `cargo nextest list --profile macos --workspace` lists tests of the 8 packages and only the
  named modules of `spindle-cli`, `spindle-qemu` and `spindle-firecracker`.
- The `macOS` job runs `task check:macos` in place of the four `cargo test` lines; its first green
  run on the pull request logs `within: <s> of 120 s`, and the report names that time beside the
  126 s of run `46285178249`.
- The set of tests that passed on that green run (the `PASS` lines of its log) equals the set the
  four `cargo test` lines passed in the last `main` run before the change (the `test ... ok` lines
  of its log), each test named by binary and path; ignored tests are compared the same way. A test
  in one set and not the other fails the acceptance, unless a commit between the two runs added or
  removed it, named with that commit. The doctest sections of the earlier log are counted and the
  count is reported (D4).
- `scripts/gate-scripts.adversary-test.sh` gains cases in its own section (D5), each with a stub
  copy of `ci.yml`, `Taskfile.yml` or `.config/nextest.toml` that fails and one that passes: the
  macOS job runs `cargo test`; `check:macos` runs nextest outside `within.sh 120`; it runs without a
  `--no-run` build first; `[profile.macos]` sets a `slow-timeout`; the macOS job does not install
  cargo-nextest before `task check:macos`; the macOS archive digest differs between two pins of the
  same archive. `task check:changed_paths_are_classified` runs them, each under 1 s.
- `task check` passes on Linux with the changed scripts, and its test step stays within 120 s.
- No test added here runs longer than 60 s; none is a Rust test.

## Scope

Lines read at fca2e6444. Every line is **cited** or **inferred**.

- `.github/workflows/ci.yml`: macOS job `:231-272`, its test step `:265-272`; new install steps for
  go-task and cargo-nextest as in the Gate `:56-83` — cited
- `.config/nextest.toml`: new `[profile.macos]` beside `[profile.postgres]` — cited
- `Taskfile.yml`: new task `check:macos` after `check:postgres:run` `:201-219`, modelled on it and
  `test:slowest` `:84-89` — cited
- `scripts/gate-scripts.adversary-test.sh`: the nextest pin checks `:167-175` and a new section
  after `:219` (D5) — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched: `kpi/`, `ess/`, `crates/` — inferred
- Would collide with:
  - `story:docs-page-check-cached` on `scripts/gate-scripts.adversary-test.sh`, planned beside this
    story, different places in the file (D5) — cited
  - `story:kpi-catalogue-specified` on `Taskfile.yml`, planned beside this story, different tasks
    (D5) — cited
  - `story:kpi-ratchet-check` on `.github/workflows/ci.yml` (the Gate step) and `Taskfile.yml`;
    ordered after this story by its `depends_on` edge — cited
  - `story:kpi-test-figures` and `story:kpi-build-figures` on `Taskfile.yml`, ordered after this
    story through `story:kpi-ratchet-check` — cited
  - `story:kpi-docs-figures` on `scripts/gate-scripts.adversary-test.sh` and
    `story:kpi-ci-job-figures` on `ci.yml` (the macOS job) and that script; both ordered after this
    story by `depends_on` edges — cited
  - any change to the nextest pin of `ci.yml` — cited

## Delivered

Wave 47, unit U1, merged into wave/47 at 1db2e78c8 (unit 9e1b518cc, adversary merge 93b7ab6b9 of 6c1c6389d, round 2 c4c6f2144). The adversary's red cases: eight macOS setups the check:macos rules passed (a bound swallowed by `|| true`, `ignore_error`, `continue-on-error` or `if: false` on the test step, a download not checked against its digest, a narrower filter, `--ignore-default-filter`, `cargo t`).

Changed from the plan, during the wave:

- `check:macos` builds and runs `-p` for the 11 packages the four `cargo test` lines built, not the workspace: 28 test binaries instead of 44, the same 1335 tests listed.
- `[profile.macos]` sets `test-threads = "num-cpus"`: the default profile's 8 threads would oversubscribe the 3-core runner.
- The check:macos rules hold the exact run line, the task's keys, the test step's keys, each install step's `shasum -a 256 --check --strict`, the filter and the nextest line.
- The test sets differ from the old lines only by platform `cfg` (5 tests built only off Linux, 13 only on Linux); every doctest section of the old log ran 0 tests, so no doctest step is kept.
- The 120 s bound on the 3-core runner is shown by the wave's pull request; on Linux the run took 29.7 s, 51.4 s with 3 threads.
