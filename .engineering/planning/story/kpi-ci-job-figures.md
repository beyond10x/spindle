---
format: aep.planning-md/3
id: story:kpi-ci-job-figures
kind: story
status: implemented
title: Each required job holds its own wall time against the baseline in its last step
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
- depends_on: story:macos-lanes-within-budget
- depends_on: story:docs-page-check-cached
- depends_on: story:kpi-docs-figures
- depends_on: story:kpi-build-figures
- depends_on: story:kpi-runtime-figures
- depends_on: story:kpi-test-figures
scope:
- confidence: cited
  path: .github/workflows/ci.yml
- confidence: cited
  path: .github/workflows/pages.yml
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: ess/kpi/ci.json
- confidence: cited
  path: kpi/baseline/ci.json
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: cited
  path: scripts/kpi-ci-span.sh
revision: 17
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T10:27:36Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":23}}}
- {from: "proposed", to: "active", at: "2026-11-30T10:27:36Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":23}}}
- {from: "active", to: "implemented", at: "2026-11-30T17:58:18Z", actor: "human:operator", revision: 17, decided_on: {"recorded":{"test_result":2,"review_outcome":27}}}
---
# Each required job holds its own wall time against the baseline in its wall step

## Outcome

The three required jobs this repository defines measure their own wall time and hold it in a wall
step at the end of the job:

| figure | job | workflow |
|---|---|---|
| `ci.gate.wall_ms` | `Gate` | `.github/workflows/ci.yml:20-136` |
| `ci.macos.wall_ms` | `macOS` | `ci.yml:232-297` |
| `ci.docs.wall_ms` | `Build documentation` | `.github/workflows/pages.yml:17-82` |

Each is lane `ci`, kind `sampled`, better `lower`, with job `gate`, `macos` and `docs`, declared by
`story:kpi-catalogue-specified` (variants of `spindle.kpi_ci.Figure`, entries of `ess/kpi/ci.json`,
D2 option B). This story records them, adds their values in `kpi/baseline/ci.json`, and sets their
bands in `ess/kpi/ci.json` with `task kpi:seed`. The first step of the job records its start. The
wall step takes the end time first, records the wall time with `spindle-kpi record
ci.<job>.wall_ms <ms>` and runs `spindle-kpi check --job <job> --lane ci --against HEAD^1`
(`story:kpi-ratchet-check`), when the job restored its Rust cache (D11). In the Gate and macOS the
wall step is the job's last step. In Build documentation it is the last step before "Upload the
exact built site" (`pages.yml:74-82`), which runs only on a push to main (D10). Every other check
step of these jobs names its own lanes and leaves out `ci`: the Gate's `task check` holds
`runtime,test,build` (`Taskfile.yml:563`, `story:kpi-ratchet-check` D8), the PostgreSQL job `test`
(`Taskfile.yml:285-286`), the docs check step `--lane docs` (`pages.yml:73`,
`story:kpi-docs-figures` D6), so no step finds a wall figure missing that only the wall step
records.

Lines are re-read at a981cd904 (`wave/52` closed, not yet on main). `story:kpi-ratchet-check`,
`story:macos-lanes-within-budget`, `story:docs-page-check-cached` and `story:kpi-runtime-figures`
are implemented; `story:kpi-test-figures` is implemented (wave 51, released 0.45.0);
`story:kpi-docs-figures` and `story:kpi-build-figures` are delivered on `wave/52` (pull request
146, merging).

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Epic: "CI figures: each
required job's wall time, measured by a last step of the job from the job's start." Measured over 20
`main` runs (inventory § 2.1): Gate 457 s median, 380 s min, 548 s max; macOS 278 / 177 / 1738 s.
Build documentation now takes 78-106 s over 8 `main` runs (wave 49-51), after
`story:docs-page-check-cached`. macOS takes 174-320 s with its cache restored and 1174-1179 s
without (runs 46380809662, 46387393288). Gate takes 410-507 s over 10 runs. These are job times.
Nothing holds a job's wall time. Its only limits are the job timeouts (30, 45, 15 minutes) and the
step bounds (`pages.yml:50` 60 s, `:59` 180 s, `within.sh 120` in `Taskfile.yml`).

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (`ess/domains/kpi.yaml:184-194`
  says "at most one entry per figure" in prose; the id is a `KpiId`, not a reference, `:18-21`)
- figure → job: each figure in the job it times — declared for the job (`job` of `spindle.kpi.Kpi`,
  `ess/domains/kpi.yaml:138-139`); the step that times it is inferable only (`measured_by` text,
  `ess/kpi/ci.json:11`, `:21`, `:31`)

## Decisions

- D1 (default A): A, the first step of each job writes `KPI_JOB_STARTED=$(date +%s)` into
  `$GITHUB_ENV`, before the checkout (`ci.yml:25`, `:237`, `pages.yml:22`); a `date` step needs no
  checkout. Seconds, because `date` on the macOS runner has no milliseconds. The figure leaves out
  "Set up job" and the post steps (the rust-cache save), which the job times of the inventory
  include. B: the last step reads the job's `started_at` from the jobs API, which needs `actions:
  read` in the workflow permissions (`ci.yml:8-9`, `pages.yml:9-10` hold `contents: read` only).
- D2 (replaces "set after at least 5 `main` runs" of revision 1, plan critics round 1 acceptance
  blocker and decision 6; which runs count is replaced by D12 in revision 6): each figure is seeded
  with `task kpi:seed` (`Taskfile.yml:588-593`) in this story's own change, from runs read through
  `gh` when it is implemented (`story:kpi-ratchet-check` D7): the span D1 measures, from the start
  of the first step after "Set up job" to the end of the step before the wall step (in Build
  documentation, before Upload). The pull request that adds the figures holds their baseline; no
  later `main` run is waited for. The macOS spread of the inventory (526 %, a tail of 1738 s) is
  not used.
- D3: the wall step runs only where the job ran its work: the Gate and macOS under
  `if: steps.paths.outputs.class == 'code'`, Build documentation under `!= 'planning'`; a
  planning-only run, seconds long, is not compared. The Build documentation condition is also
  required by `gate-scripts.adversary-test.sh:729` on every step that runs cargo, so no other
  condition goes into its `if:`. On a push every job is class `code`
  (`scripts/changed-paths.sh:53-65`).
- D4: `common / Security and privacy`, the fourth required check, is a reusable workflow of
  `beyond10x/gates` (`.github/workflows/shared-gates.yml`); its steps are not in this repository,
  so it gets no figure here, and the report names it as not covered.
- D5: replaced by D11 in revision 6 (it re-seeded the band with `authorized_by` when a pull request
  restored a cache of another key).
- D6 (plan critics round 1, design and parallel safety): the lane filter is `story:kpi-ratchet-check`'s,
  so this story edits nothing under `crates/spindle-kpi/` and nothing in `Taskfile.yml`.
- D7 (plan critics round 1, scope note): every check step on CI passes `--against HEAD^1`
  (`story:kpi-ratchet-check` D2). All three checkouts have `fetch-depth: 2` (`ci.yml:28`, `:240`,
  `pages.yml:25`), and `ci.yml:17` sets `KPI_AGAINST: HEAD^1`, which `task check:kpi` already
  reads. The pull request that adds `kpi/baseline/ci.json` gets a note that the file is not on
  `HEAD^1`, and its own figure is still compared (`crates/spindle-kpi/src/rules.rs:227-232`).
- D8 (coordinator's decision after round 1, catalogue D2 option B): the three ids and their
  catalogue entries are declared by `story:kpi-catalogue-specified`; this story touches no ESS
  source and no generated output, and of `ess/` only its own catalogue `ess/kpi/ci.json`, whose
  bands `kpi:seed` sets. A figure id it finds it needs beyond those three is added to
  `ess/domains/kpi-ci.yaml` and `ess/kpi/ci.json` with a regeneration, and to the table of
  `scripts/kpi-catalogue.adversary-test.sh`, whose count check (`[ "$n" -eq 37 ]`, line 91) and
  per-lane enum comparison (lines 97-101) move with it; the report states it as a departure.
- D9 (round 3, coordinator's decision; `story:kpi-test-figures` D9): `check:kpi-catalogue-adversary`
  in `task check` compares `ess/kpi/ci.json` with the table in
  `scripts/kpi-catalogue.adversary-test.sh` (compared at line 104), which pins the three figures as
  `p20`, `empty` and `p37` (lines 62-64). In the same change as the seed, this story edits lines
  62-64 to the tolerances `kpi:seed` wrote. All three rows take the percent `kpi:seed` writes from
  the spread (`crates/spindle-kpi/src/baseline.rs:242-245`). A band wider than p20 (Gate) or p37
  (docs) is refused without `AUTHORIZED_BY` (`baseline.rs:251-256`); `ci.macos.wall_ms` has no
  percent yet, so its first band needs none. It lands last of the lane stories (`depends_on` on
  test, build, docs), so the table's other lanes are already final when it edits these lines.
- D10 (coordinator's decision, revision 6; D-a option A): the Build documentation wall step goes
  between "Hold the docs figures" (`pages.yml:71-73`) and "Upload the exact built site"
  (`:74-82`), so pull request and `main` runs time the same span. Its `if:` is exactly
  `steps.paths.outputs.class != 'planning'` (`gate-scripts.adversary-test.sh:729`, the wanted
  value at `:675`). The adversary case of `pages.yml` exempts Upload as the only step after the wall
  step. The catalogue entry's `measured_by` says "in the last step" (`ess/kpi/ci.json:31`); this
  story rewrites that text to name the last step before Upload, in the same edit of
  `ess/kpi/ci.json` as the seed. No check reads `measured_by` of lane `ci` (the parse at
  `gate-scripts.adversary-test.sh:941` reads `ess/kpi/docs.json`, `:927`).
- D11 (coordinator's decision, revision 6; D-b option A; replaces D5): the three rust-cache steps
  get `id: cache` (`ci.yml:127`, `:252`, `pages.yml:39`), on the line after `- uses:
  Swatinem/rust-cache@…`, so the pin readers at `gate-scripts.adversary-test.sh:667` and `:922`
  still match. The wall step gets the output as `env: KPI_CACHE_HIT: ${{
  steps.cache.outputs.cache-hit }}`; when it is not `true`, the step prints `not held: cache miss`
  and exits 0 without a record or a check. The test sits inside `run:`, not in `if:` (D3, D10). The
  seed uses only runs that restored the cache. Unverified: what `cache-hit` reports on a pull
  request that restores `main`'s cache (an exact key match or not). The implementor reads it in
  rust-cache's `action.yml` or source at the pinned commit `6323deb102c322ba6fcbdcafc7e3dddab59af2b6`
  and reports the file and line.
- D12 (coordinator's decision, revision 6; D-c option C; replaces the run selection of D2): no
  `main` run exists after the dependency stories (wave 52 is not on main at a981cd904). macOS is
  seeded from the 20 most recent `main` runs that restored the cache, whose steps between
  the checkout and the wall step's position are unchanged by this story (the story adds only the
  start step, the wall step and `id: cache`). Step start and end times come from `gh api
  repos/beyond10x/spindle/actions/runs/<id>/jobs` (`.../runs/<id>/attempts/<n>/jobs` for a re-run);
  run ids are written as `<id>` or `<id>/<attempt>`, which the seed file accepts
  (`baseline.rs:177-201`). In the Gate the span ends with the step `Gate` (`ci.yml:130-132`),
  because "The planning store validates" (`:134-136`) is skipped on class `code`. Wave 52 changed
  what the Gate and Build documentation run (the Gate's `task check` gained `kpi:measure:build` and
  the build record, `Taskfile.yml:45`, `:135-136`; Build documentation gained the untimed generator
  step and the docs figures), so `main` runs before wave 52 do not time the same work. This story
  commits the seeds of b9b1dc193: macOS from 31 `main` runs, the Gate from 20 `main` runs, and
  Build documentation from 7 runs, all of which restored the cache. Each band is taken by `task
  kpi:seed FIGURE=ci.<job>.wall_ms RUNS=<file>`, and a band wider than the catalogue's needs
  `AUTHORIZED_BY=approval-record:wave53-approval`, named in the report.
  Revision 8 (coordinator's decision after plan critics round 1 of
  `story:kpi-sampled-band-holds-runner-spread`): the re-seed of the Gate and Build documentation
  from at least 5 attempts of the pull request's own jobs does not happen in this story. It passes
  to `story:kpi-sampled-band-holds-runner-spread`, which depends on this story and owns both
  entries. That story keeps the Gate's 20-run `main` seed and rebands it, and seeds
  `ci.docs.wall_ms` fresh from 20 attempts of pull request 149's Build documentation job.
- D13 (coordinator's decision, revision 6; D-d option A): a run faster than the band fails as
  improved-not-taken (`rules.rs:291-303`; both directions `:283-303`) and is answered by a re-seed
  with `task kpi:seed`; a better median needs no decision. No change to `crates/spindle-kpi/` (D6
  stands).
- D14 (coordinator's decision, revision 6; D-e option A): `spindle-kpi` is not built in the macOS
  job (`cargo check` and `clippy` produce no binary). On macOS the wall step takes the end time
  first, then runs `cargo run -q --locked -p spindle-kpi -- record ci.macos.wall_ms <ms>` and
  `cargo run -q --locked -p spindle-kpi -- check --job macos --lane ci --against HEAD^1`. The
  compile is not part of the figure. The Gate's and docs' wall steps take the end time first too,
  and all three call `spindle-kpi` the same way, through `cargo run -q --locked -p spindle-kpi --`
  (already built in the Gate by `task check` and in Build documentation at `pages.yml:53`).

## Acceptance

The Gate, macOS and Build documentation jobs each hold their own wall time in their wall step,
against a baseline seeded in this story's own pull request, and a run without its Rust cache is
reported as not held.

- Each of the three jobs has the start step first, before the checkout, and a wall step that records
  its wall figure and runs `spindle-kpi check --job <job> --lane ci --against HEAD^1` under the
  `if:` of D3: the last step of the Gate and macOS, and in Build documentation followed only by
  "Upload the exact built site".
- A case in `scripts/gate-scripts.adversary-test.sh` (run by `task check:changed_paths_are_classified`)
  fails on a stub `ci.yml` or `pages.yml` where a required job lacks the start step or has it after
  the checkout, has a step after the wall step other than "Upload the exact built site", runs the
  wall step on a planning-only change, has a wall step without `--lane ci`, or has a rust-cache step
  without `id: cache`; it passes on this tree; under 1 s.
- A cold run is reported as not held, not as worse: a case in the same script runs each wall step's
  `run:` text with `KPI_CACHE_HIT=false` and a stub `cargo` that fails when called, and sees
  `not held: cache miss`, exit 0 and no call; with `KPI_CACHE_HIT=true` it sees the stub called with
  `record ci.<job>.wall_ms` and then `check --job <job> --lane ci --against HEAD^1`.
- `kpi/baseline/ci.json` holds one entry per variant of `spindle.kpi_ci.Figure`, each with a
  `spread` of at least 20 runs (macOS 31, the Gate 20 `main` runs), or for `ci.docs.wall_ms` the
  7 runs of b9b1dc193, whose re-seed from 20 runs passes to
  `story:kpi-sampled-band-holds-runner-spread` (D12, revision 8). The `first_run` and `last_run`
  of each spread are runs that restored the cache;
  `ess/kpi/ci.json` holds their bands; the wall steps' `spindle-kpi check` reads both without a
  parse error.
- The `measured_by` of `ci.docs.wall_ms` in `ess/kpi/ci.json` names the step before "Upload the
  exact built site" and none of the three `measured_by` texts says "in the last step" where the
  wall step is not the job's last (D10): `grep -n "measured_by" ess/kpi/ci.json` shows it, and a
  case in `scripts/gate-scripts.adversary-test.sh` fails on a stub catalogue whose docs entry still
  says "in the last step".
- On the pull request's last run, each job log shows its wall figure compared and passing, with no
  "not held" line for lane `ci`; the report names the three values beside the seed medians and the
  inventory medians, lists the run ids each was seeded from, and names any band set with
  `AUTHORIZED_BY=approval-record:wave53-approval`.
- The report states what rust-cache's `cache-hit` reports on a pull request that restores `main`'s
  cache, with the file and line read at the pinned commit (D11).
- After the seed, lines 62-64 of the table in `scripts/kpi-catalogue.adversary-test.sh` carry the
  tolerances `ess/kpi/ci.json` holds and `task check:kpi-catalogue-adversary` passes.
- `git diff --stat` of the change against its base lists nothing under `crates/spindle-kpi/` and
  not `Taskfile.yml` (D6, D13).
- `task check` passes and does not compare lane `ci`; its test step stays within 120 s and no test
  runs over 60 s.

## Scope

Derived 2026-11-30 by `story-scoper`, lines read at a981cd904 (`wave/52` closed, not on main),
adjusted to D10-D14 in revision 6. Every line is **cited** (read from the story or the tree) or
**inferred** (a reading that could be wrong).

- **Primary surface:** `.github/workflows/ci.yml` and `.github/workflows/pages.yml`, the three
  required jobs — cited
- **Files:** `.github/workflows/ci.yml`: Gate job `:20-136`, steps `:24-136`, first step checkout
  `:25-28`, rust-cache `:127-128` (gets `id: cache`), step `Gate` `:130-132`, last step "The
  planning store validates" `:134-136` (the wall step goes after it); macOS job `:232-297`, steps
  `:236-297`, checkout `:237-240`, rust-cache `:252-253` (gets `id: cache`), last step "The
  in-process test lanes" `:295-297` (the wall step goes after it); workflow env `KPI_AGAINST:
  HEAD^1` `:17` — cited
- **Files:** `.github/workflows/pages.yml`: Build documentation job `:17-82`, steps `:21-82`,
  checkout `:22-25`, rust-cache `:39-40` (gets `id: cache`), docs check "Hold the docs figures"
  `:71-73` (`--lane docs`), last step "Upload the exact built site" `:74-82` (main push only); the
  wall step goes between them (D10) — cited
- **Files:** `kpi/baseline/ci.json` (new); `ess/kpi/ci.json`, the three tolerances `kpi:seed`
  writes and the docs entry's `measured_by` at `:31` (D10) — cited
- **Files:** `scripts/kpi-catalogue.adversary-test.sh:62-64`, the ci rows of the table (count
  `:91`, enum compare `:97-101`, catalogue compare `:104`) — cited
- **Also likely:** `scripts/gate-scripts.adversary-test.sh`, the new workflow case beside
  `macos_faults` (`:328-410`) and the `pages.yml` section (`:645-1031`: `pages_departures` from
  `:661`, `pages_kpi_departures` from `:935`); `pages_departures` (`:729`) requires `if:
  steps.paths.outputs.class != 'planning'` exactly on every cargo step of Build documentation, and
  `:667`, `:922` read the rust-cache pin from the `- uses:` line — inferred
- **Documents:** `CHANGELOG.md` one line, not a scope entry — inferred
- **Not touched:** `crates/spindle-kpi/`, `Taskfile.yml` (D6, D13); ESS sources and generated
  output (D8) — cited
- **Confidence:** high for the workflow lines, read at a981cd904; medium for the adversary script
  placement
- **Would collide with:** any unit touching the Gate or macOS job of `ci.yml`, the Build
  documentation job of `pages.yml`, the ci rows of the `kpi-catalogue.adversary-test.sh` table,
  `ess/kpi/ci.json`, or the macOS and `pages.yml` sections of `gate-scripts.adversary-test.sh` —
  cited
- **Safety fact:** no other check step of these jobs reads lane `ci`, so a wall figure recorded
  only in the wall step is never reported missing: `Taskfile.yml:563` (check:kpi default
  `runtime,test,build`), `Taskfile.yml:285-286` (postgres `LANES=test`), `pages.yml:73` (`--lane
  docs`) — level 2, unproven

## Delivered

Wave 53, unit U1, merged into wave/53 at 2a63c06fc and a64d4cdac (unit 34915bdee, adversary merge 4b235b986 of d514ab7db, round 2 b9b1dc193, round 3 aa64764f3). The Gate, macOS and Build documentation jobs each write `KPI_JOB_STARTED` in a first step before the checkout and end with a step "Hold the job's wall time" (in Build documentation, the last step before "Upload the exact built site"): it takes the end time first, then records `ci.<job>.wall_ms` and runs `spindle-kpi check --job <job> --lane ci --against HEAD^1`. The three rust-cache steps carry `id: cache`; a run whose cache was not restored by its exact key prints `not held: cache miss` and exits 0. `scripts/kpi-ci-span.sh` reads a job's span from the step times of the jobs API and writes the runs file `task kpi:seed` reads. `kpi/baseline/ci.json` holds the three figures; macOS is seeded from 31 cache-restored `main` runs, the Gate from 20, and Build documentation from 20 attempts of pull request 149's job (run 46411284374) by `story:kpi-sampled-band-holds-runner-spread`, which owns the Gate and docs seeds after revision 8.

The adversary found five red cases: the baseline lacked two of the three figures, so the lane-wide `unmatched` rule failed all three jobs; a wall step that compiles before it reads the clock passed the structure check (three jobs); and the span helper counted Upload on a docs run without a wall step. Round 2 holds `ended=$(date +%s)` as the wall step's first line, ends the span before Upload, seeds all three figures and checks that each band covers its seed with one second of margin.

Changed from the plan, during the wave:

- Round 3: pull request 149's first runs failed every wall step with `unexpected EOF while looking for matching` quote. GitHub runs `run:` under `bash -e`, and the start-step guard held an apostrophe inside `${...:?}`, which bash reads as an opening quote. The cases ran the steps under `sh`, which accepted it. The guard's message has no quote now, the cases run every wall step under `bash -e` and `bash -n`, and a structural case refuses a quote inside `${...}`.
- rust-cache at 6323deb reports `cache-hit` true only on an exact key match (`src/restore.ts:44-48`, `:62`); the key holds no branch, so a pull request that restores `main`'s entry reads `true`, and one that changes the lock, any line of a manifest other than its version, or the toolchain reads `false` and is not held: the key hashes each parsed manifest without its version, so pull request 149's change to `spindle-kpi`'s `description` missed the cache on all three jobs until it was reverted.
- 14 of the 31 macOS seed runs predate the current macOS steps; their spans (173-343 s) overlap the newer ones (169-341 s).
- `AGENTS.md` gained one sentence on the start and wall steps and the span helper.
