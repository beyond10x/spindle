---
format: aep.planning-md/3
id: story:kpi-ci-job-figures
kind: story
status: draft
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
scope:
- confidence: cited
  path: .github/workflows/ci.yml
- confidence: cited
  path: .github/workflows/pages.yml
- confidence: cited
  path: ess/kpi/ci.json
- confidence: cited
  path: kpi/baseline/ci.json
- confidence: inferred
  path: scripts/gate-scripts.adversary-test.sh
revision: 8
---
# Each required job holds its own wall time against the baseline in its last step

## Outcome

The three required jobs this repository defines measure their own wall time and hold it in their
last step:

| figure | job | workflow |
|---|---|---|
| `ci.gate.wall_ms` | `Gate` | `.github/workflows/ci.yml:20-136` |
| `ci.macos.wall_ms` | `macOS` | `ci.yml:232-298` |
| `ci.docs.wall_ms` | `Build documentation` | `.github/workflows/pages.yml:17-62` |

Each is lane `ci`, kind `sampled`, better `lower`, with job `gate`, `macos` and `docs`, declared by
`story:kpi-catalogue-specified` (variants of `spindle.kpi_ci.Figure`, entries of `ess/kpi/ci.json`,
D2 option B). This story records them, adds their values in `kpi/baseline/ci.json`, and sets their
bands in `ess/kpi/ci.json` with `task kpi:seed`. The first step of the job
records its start; the last step computes the wall time, records it with `spindle-kpi record
ci.<job>.wall_ms <ms>` and runs `spindle-kpi check --job <job> --lane ci --against HEAD^1`
(`story:kpi-ratchet-check`). Every other check step of these jobs names its own lanes and leaves
out `ci`: the Gate's `task check` holds `runtime,test,build` (`story:kpi-ratchet-check` D8), the
docs check step `--lane docs` (`story:kpi-docs-figures` D6), so no step finds a wall figure
missing that only the last step records.

Lines are re-read at 49631a56b (`wave/49` closed), where `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are implemented.

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Epic: "CI figures: each
required job's wall time, measured by a last step of the job from the job's start." Measured over 20
`main` runs (inventory § 2.1): Gate 457 s median, 380 s min, 548 s max; macOS 278 / 177 / 1738 s;
Build documentation 408 / 343 / 557 s. Nothing holds a job time today; the job timeouts (30, 45,
15 minutes) are the only limits.

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: each figure in the job it times — inferable (inferred from `Taskfile.yml:91-96`;
  no ess/1 document declares it)

## Decisions

- D1 (default A): A, the first step of each job writes `KPI_JOB_STARTED=$(date +%s)` into
  `$GITHUB_ENV`, before the checkout; seconds, because `date` on the macOS runner has no
  milliseconds. The figure leaves out "Set up job" and the post steps (the rust-cache save), which
  the job times of the inventory include. B: the last step reads the job's `started_at` from the
  jobs API, which needs `actions: read` in the workflow permissions (`ci.yml:8-9`, `pages.yml:9-10`
  hold `contents: read` only).
- D2 (replaces "set after at least 5 `main` runs" of revision 1, plan critics round 1 acceptance
  blocker and decision 6): each figure is seeded with `task kpi:seed` in this story's own change,
  from runs read through `gh` when it is implemented (`story:kpi-ratchet-check` D7): the span D1
  measures, from the start of the first step after "Set up job" to the end of the last step before
  the post steps, read from the jobs API step times of the last 20 `main` runs of the job whose
  changed paths were class `code` (`docs` or `code` for Build documentation). A story of this epic
  that changes the job's time (`story:macos-lanes-within-budget` for macOS,
  `story:docs-page-check-cached` and `story:kpi-docs-figures` for Build documentation,
  `story:kpi-test-figures`, `story:kpi-build-figures` and `story:kpi-runtime-figures` for the Gate)
  has merged before this one (the `depends_on` edges); only runs after the last of them count, and
  when fewer than 5 exist, the pull request's own job is re-run (`gh run rerun --job`) until 5
  exist. The pull request that adds the figures holds their baseline; no later `main` run is waited
  for. The macOS spread of the inventory (526 %, a tail of 1738 s) is not used.
- D3: the last step runs only where the job ran its work: the Gate and macOS under
  `if: steps.paths.outputs.class == 'code'`, Build documentation under `!= 'planning'`; a
  planning-only run, seconds long, is not compared.
- D4: `common / Security and privacy`, the fourth required check, is a reusable workflow of
  `beyond10x/gates` (`.github/workflows/shared-gates.yml`); its steps are not in this repository,
  so it gets no figure here, and the report names it as not covered.
- D5: a pull request run is held to the band of D2; a pull request that restores a cache of another
  key may be slower than that band, and the band is seeded again with `authorized_by` when that is
  the cause.
- D6 (plan critics round 1, design and parallel safety): the lane filter is `story:kpi-ratchet-check`'s,
  so this story edits nothing under `crates/spindle-kpi/` and nothing in `Taskfile.yml`.
- D7 (plan critics round 1, scope note): every check step on CI passes `--against HEAD^1`
  (`story:kpi-ratchet-check` D2); the macOS and Build documentation checkouts have `fetch-depth: 2`
  (`ci.yml:240`, `pages.yml:25`).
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
  62-64 to the tolerances `kpi:seed` wrote (`ci.macos.wall_ms` goes from `empty` to a percent).
  It lands last of the lane stories (`depends_on` on test, build, docs), so the table's other
  lanes are already final when it edits these lines.

## Acceptance

The Gate, macOS and Build documentation jobs each hold their own wall time in their last step, against a baseline seeded in this story's own pull request.

- Each of the three jobs has the start step first and, last, a step that records its wall figure
  and runs `spindle-kpi check --job <job> --lane ci --against HEAD^1`, under the `if:` of D3.
- A case in `scripts/gate-scripts.adversary-test.sh` fails on a stub `ci.yml` or `pages.yml` where a
  required job lacks the start step, has a step after the check step, runs the check on a
  planning-only change, or has a check step without a `--lane`; it passes on this tree; under 1 s.
- `kpi/baseline/ci.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_ci.Figure`, each with its `spread` and run ids per D2, whose bands `ess/kpi/ci.json`
  holds; each last step holds the lane (no "not held" line for `ci`).
- On the pull request, each job log shows its wall figure compared and passing; the report names
  the three values beside the inventory medians and lists the runs each was seeded from.
- After the seed, lines 62-64 of the table in `scripts/kpi-catalogue.adversary-test.sh` carry the
  tolerances `ess/kpi/ci.json` holds and `task check:kpi-catalogue-adversary` passes.
- `task check` passes and does not compare lane `ci`; its test step stays within 120 s.

## Scope

Lines read at 49631a56b. Every line is **cited** or **inferred**.

- `.github/workflows/ci.yml`: Gate steps `:24-136`, macOS steps `:236-298` — cited
- `.github/workflows/pages.yml`: steps `:21-62` — cited
- `scripts/gate-scripts.adversary-test.sh` (the workflow case) — inferred
- `scripts/kpi-catalogue.adversary-test.sh` lines 62-64, the ci lane's tolerances (D9), after the
  test, build and docs stories edit their lines (`depends_on`) — cited
- `kpi/baseline/ci.json` (new); `ess/kpi/ci.json`, the bands (D8) — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched: `crates/spindle-kpi/`, `Taskfile.yml` (D6); the ESS sources and the generated
  projections (D8) — inferred
- Would collide with: `story:macos-lanes-within-budget` and `story:kpi-ratchet-check` (`ci.yml`),
  `story:docs-page-check-cached` and `story:kpi-docs-figures` (`pages.yml`, the script),
  `story:kpi-catalogue-specified` (`ess/kpi/ci.json`), all ordered before this story by
  `depends_on` edges — cited
