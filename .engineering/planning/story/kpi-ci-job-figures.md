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
- depends_on: story:kpi-gate-binary-figure
- depends_on: story:kpi-docs-figures
revision: 1
---
# Each required job holds its own wall time against the baseline in its last step

## Outcome

The three required jobs this repository defines measure their own wall time and hold it with
`spindle-kpi` in their last step:

| figure | job | workflow |
|---|---|---|
| `ci.gate.wall_ms` | `Gate` | `.github/workflows/ci.yml:19-135` |
| `ci.macos.wall_ms` | `macOS` | `ci.yml:231-272` |
| `ci.docs.wall_ms` | `Build documentation` | `.github/workflows/pages.yml:17-61` |

Each is lane `ci`, kind `sampled`, better `lower`. The first step of the job records its start;
the last step computes the wall time, writes it to `target/kpi/measured/ci.json` and runs
`spindle-kpi check --job <job> --lane ci`. The check that `task check` runs inside the Gate holds
every lane but `ci` (`--lane` filter, added to `spindle-kpi` here).

Lines are read at 0ee48e922 (`wave/47`).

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
- D2: values and bands are set after `story:macos-lanes-within-budget`,
  `story:docs-page-check-cached`, `story:kpi-gate-binary-figure` and `story:kpi-docs-figures` land,
  since each changes a job time: the value is the median of the `main` runs measured by this step,
  at least 5, recorded in `spread`; the band is the larger of the inventory spread of the job (D5 of
  `story:kpi-catalogue-specified`: Gate 20 %, Build documentation 37 %) and the spread of those
  runs. The macOS band from the inventory (526 %, a tail of 1738 s) is not used; its band comes from
  runs after the 120 s bound.
- D3: the last step runs only where the job ran its work: the Gate and macOS under
  `if: steps.paths.outputs.class == 'code'`, Build documentation under `!= 'planning'`; a
  planning-only run, seconds long, is not compared.
- D4: `common / Security and privacy`, the fourth required check, is a reusable workflow of
  `beyond10x/gates` (`.github/workflows/shared-gates.yml`); its steps are not in this repository,
  so it gets no figure here, and the report names it as not covered.
- D5: a pull request run is held to the band set from `main` runs; a pull request that restores a
  cache of another key may be slower, and the report of the first 5 pull requests after the merge
  says whether any failed only on this figure.

## Acceptance

The Gate, macOS and Build documentation jobs each hold their own wall time in their last step.

- `spindle-kpi check --lane <lane>` holds only the figures of that lane, with a red and a green
  case in `crates/spindle-kpi/tests/spindle-kpi/`; `task check` runs the check without lane `ci`.
- Each of the three jobs has the start step first and the check step last, under the `if:` of D3.
- A case in `scripts/gate-scripts.adversary-test.sh` fails on a stub `ci.yml` or `pages.yml` where a
  required job lacks the start step, has a step after the check step, or runs the check on a
  planning-only change; it passes on this tree; under 1 s.
- `kpi/baseline.json` holds the three figures with `spread` and band per D2.
- On the pull request, each job log shows its wall figure compared and passing; the report names
  the three values beside the inventory medians.
- `task check` passes; its test step stays within 120 s.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `.github/workflows/ci.yml`: Gate steps `:23-135`, macOS steps `:235-272` — cited
- `.github/workflows/pages.yml`: steps `:21-61` — cited
- `crates/spindle-kpi/src/` (`--lane`) and its tests; `Taskfile.yml` `check:kpi` — inferred
- `scripts/gate-scripts.adversary-test.sh` — inferred
- `kpi/baseline.json` — cited; `CHANGELOG.md` — inferred
- Would collide with: `story:macos-lanes-within-budget` (macOS job), `story:docs-page-check-cached`
  and `story:kpi-docs-figures` (`pages.yml`), every lane story on `kpi/baseline.json` — cited

