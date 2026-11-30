---
format: aep.planning-md/3
id: story:docs-page-check-cached
kind: story
status: implemented
title: The generated-page check of Build documentation compiles from a restored cache
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
scope:
- confidence: cited
  path: .github/workflows/pages.yml
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T18:23:05Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T18:23:06Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-29T19:41:34Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# The generated-page check of Build documentation compiles from a restored cache

## Outcome

The step "Check generated pages" of the required `Build documentation` job
(`.github/workflows/pages.yml:39-41`, `cargo run --locked -p spindle-docs -- generate --check`) no
longer compiles `spindle-docs` and its dependency `spindle-cli` (`crates/spindle-docs/Cargo.toml`,
`spindle-cli = { path = "../spindle-cli" }`) from nothing on every run. The later steps that build
the same crate (`cargo test -p spindle-docs` and `provenance`, `pages.yml:48-52`) keep reusing what
the first step built. The step runs under `sh scripts/within.sh <bound>`, with a bound that holds on
a cold cache too (D3), so a hang ends the step and a cache miss (a `Cargo.lock` or toolchain change)
does not.

Lines are read at fca2e6444 (`wave/47`); outside the planning store the tree equals 0ee48e922.

## Why

The owner, 2026-11-29: "Then make sure we never go below it - not only runtime, also CI,
build-time, etc". Epic D3: "the generated-page check stops compiling `spindle-cli` uncached".

Measured (inventory 2026-11-29): `Build documentation` took 408 s median, 343 s min, 557 s max over
the last 20 `main` runs; in the last of them "Check generated pages" took 499 s of the 557 s job, a
cold compile. The job restores no Rust cache (`pages.yml:29-41`: an npm cache only); the Gate
restores one (`ci.yml:126-127`) and runs the same check in `docs-check` (`Taskfile.yml:297-300`)
in 11.5 s.

## Decisions

- D1 (default A): A, `Swatinem/rust-cache` at the commit the Gate pins
  (`6323deb102c322ba6fcbdcafc7e3dddab59af2b6`, `ci.yml:126`) runs after the toolchain step and
  before "Check generated pages", under the same `if: steps.paths.outputs.class != 'planning'`; the job
  moves from `ubuntu-latest` (`pages.yml:19`) to `ubuntu-24.04`, the image of every `ci.yml` job, so
  the cache key does not change when `ubuntu-latest` moves. B: `spindle-docs` reads the CLI
  definition from a small crate that holds `spindle_cli::cli::Cli` (`crates/spindle-docs/src/cli.rs:14`),
  so it no longer depends on all of `spindle-cli`; a change of crate structure. C: the job runs the
  check only for a docs-class change, where the Gate does not run `docs-check`.
- D2: no `RUSTC_WRAPPER` or sccache setting is added; the forge has no wrapper
  (the workspace rules § One compile cache).
- D3 (plan critics round 1, acceptance note): the bound is set from the cold time, not the warm
  one. The pull request's first run of the job has no cache for its new key and compiles cold; the
  second restores it. The bound is the cold step time of that first run plus 25 %, rounded up to a
  whole minute (499 s today would give 660 s), under the job's 15-minute timeout (`pages.yml:20`).
  The warm time is the figure `docs.page_check_ms` that `story:kpi-docs-figures` holds; a bound of
  120 s would fail the required job on every cache miss.
- D4 (plan critics round 1, parallel safety): this story is planned beside
  `story:macos-lanes-within-budget`. Its case in `scripts/gate-scripts.adversary-test.sh` is a
  section of its own, `# --- pages.yml: Build documentation`, at the end of the file before the
  summary (`:325-330`), not among the `ci.yml` pin cases `:161-219` that story edits.
- D5: the acceptance closes on the pull request's own runs; it waits for no `main` run.

## Acceptance

Build documentation restores a Rust cache, its generated-page check runs under a bound set from the cold time, and the warm check is reported against the 499 s measured on `main`.

- `pages.yml` restores a Rust cache before the first `cargo` step, runs on `ubuntu-24.04`, and runs
  "Check generated pages" under `sh scripts/within.sh <bound>` with the bound of D3.
- On the pull request, the first run of `Build documentation` logs a cache miss and the second a
  cache hit; the report names the step time of "Check generated pages" and the job wall of both
  runs from the jobs API (`gh run view <id> --json jobs`), beside the 499 s and 557 s measured on
  `main`, and the bound derived from the first.
- The second run's "Check generated pages" ends under 120 s.
- A case in `scripts/gate-scripts.adversary-test.sh` (D4) fails on a stub `pages.yml` that runs
  `cargo` before a `Swatinem/rust-cache` step, pins it at another commit than `ci.yml`, or runs
  "Check generated pages" outside `within.sh`, and passes on this tree; it runs under 1 s in
  `task check:changed_paths_are_classified`.
- A planning-only change still skips every Rust step of the job (`scripts/changed-paths.sh`
  class `planning`).

## Scope

Lines read at fca2e6444. Every line is **cited** or **inferred**.

- `.github/workflows/pages.yml`: `runs-on` `:19`, toolchain `:35-38`, new cache step, "Check
  generated pages" `:39-41` — cited
- `scripts/gate-scripts.adversary-test.sh`: one new section before the summary `:325-330` (D4) —
  cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched under D1 A: `crates/spindle-docs`, `crates/spindle-cli`, `Taskfile.yml` — inferred
- Would collide with:
  - `story:macos-lanes-within-budget` on `scripts/gate-scripts.adversary-test.sh`, planned beside
    this story, different places in the file (D4) — cited
  - `story:kpi-docs-figures` (the same step of `pages.yml`, and the script) and
    `story:kpi-ci-job-figures` (`pages.yml`, the script); both ordered after this story by
    `depends_on` edges — cited

## Delivered

Wave 47, unit U2, merged into wave/47 at f64fae64a (unit 881f8aab5, adversary merge 31ccfcf87 of 2a9d02cad, round 2 a4419545e). The adversary's red cases: the pages.yml rules passed a cache step before the toolchain step, `continue-on-error` on the page check, and a cache step with `cache-targets: false`.

Changed from the plan, during the wave:

- The bound is 660 s: the slowest cold "Check generated pages" step of the last 20 `main` runs (499 s, run 46285178223) plus 25 %, rounded up to a whole minute. The 20 runs are named in the unit's commit body.
- "Check generated pages" carries `timeout-minutes: 11`, so a hang ends the step; `within.sh` fails a step only after its command ends.
- The rules refuse any input on the cache step, `continue-on-error` on any step or the job, a toolchain step after the cache, and a step timeout other than the bound rounded up.
- A warm run still compiles `spindle-cli` and its workspace dependencies (rust-cache drops workspace crates): about 11.5 s, as the Gate's docs check on the same pin shows. A silent cache loss stays under the 660 s bound; the warm time is `story:kpi-docs-figures`' figure.
