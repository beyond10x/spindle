---
format: aep.planning-md/3
id: story:kpi-docs-figures
kind: story
status: draft
title: Build documentation holds the time of the docs build and of the generated-page check
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
- depends_on: story:docs-page-check-cached
- depends_on: story:kpi-test-figures
- depends_on: story:macos-lanes-within-budget
scope:
- confidence: cited
  path: .github/workflows/pages.yml
- confidence: cited
  path: ess/kpi/docs.json
- confidence: cited
  path: kpi/baseline/docs.json
- confidence: inferred
  path: scripts/gate-scripts.adversary-test.sh
revision: 6
---
# Build documentation holds the time of the docs build and of the generated-page check

## Outcome

The required `Build documentation` job (`.github/workflows/pages.yml`) times two of its steps,
records each through `spindle-kpi record` (`story:kpi-ratchet-check`), and holds them with
`spindle-kpi check --job docs --lane docs --against HEAD^1` in a step after "Bind the built site to
its source commit" (`:48-52`):

| figure | step | kind | better |
|---|---|---|---|
| `docs.page_check_ms` | "Check generated pages" (`:39-41`) | sampled | lower |
| `docs.build_ms` | "Build the Docusaurus site" (`:42-44`, `npm ci` and `npm run build`) | sampled | lower |

Both are lane `docs`, job `docs`, declared by `story:kpi-catalogue-specified` (variants of
`spindle.kpi_docs.Figure`, entries of `ess/kpi/docs.json`, D2 option B). This story records them,
adds their values in `kpi/baseline/docs.json`, and sets their bands in `ess/kpi/docs.json` with
`task kpi:seed`. Each step runs under `sh scripts/within.sh <bound>` with
`WITHIN_RECORD` (`story:kpi-test-figures` D1); `spindle-kpi record <id> --from-file` turns the
integer it writes into a measurement, so no step writes measurement JSON.

Lines are read at fca2e6444 (`wave/47`); outside the planning store the tree equals 0ee48e922.

## Why

Epic: "Docs figures: the docs build and the generated-page check's time". Measured (inventory
§ 2.1, § 3): "Check generated pages" 499 s in the last `main` run, a cold compile;
`npm run build` 38 s in one run; the job 408 s median, 557 s max over 20 `main` runs.

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: both in Build documentation — inferable (inferred from `Taskfile.yml:91-96`; no
  ess/1 document declares it)

## Decisions

- D1 (replaces "at least 5 `main` runs after the change", round 1 decision 6): both figures are
  seeded with `task kpi:seed` when this story is implemented, from step times read through `gh`
  (the jobs API, `gh run view <id> --json jobs`; `story:kpi-ratchet-check` D7). `docs.build_ms`:
  the last 20 `main` runs of the job that ran the step. `docs.page_check_ms`: the `main` runs since
  `story:docs-page-check-cached` merged that restored a cache; when fewer than 5 exist, the pull
  request's own job is re-run (`gh run rerun --job`) until 5 warm runs exist. The 499 s cold
  figure is not a baseline. The spread records how many runs and their ids. No later `main` run is
  waited for.
- D2: bands follow `story:kpi-catalogue-specified` D5 over those runs.
- D3 (replaces the 120 s bound of revision 1, round 1 decision 11): "Check generated pages" keeps
  the bound `story:docs-page-check-cached` set from the cold time; this story only adds
  `WITHIN_RECORD` and the `record` call. The docs build gets 600 s; it is not a test and its bound
  only catches a hang.
- D4: the compared revision is `HEAD^1`, as in the Gate (`story:kpi-ratchet-check` D2); the job
  checks out with `fetch-depth: 2` (`pages.yml:25`).
- D5: on a planning-only change the job runs no step of the site (`if: class != planning`) and the
  record and check steps are skipped the same way.
- D6 (plan critics round 1, design): the check step names `--lane docs`, so the job's wall figure
  `ci.docs.wall_ms`, recorded only by the last step `story:kpi-ci-job-figures` adds, is not
  `missing` here.
- D7 (plan critics round 1, parallel safety): its adversary case goes into the `pages.yml` section
  `story:docs-page-check-cached` adds to `scripts/gate-scripts.adversary-test.sh`; this story is
  ordered after that story and after `story:macos-lanes-within-budget`, which edits the same script.
- D8 (coordinator's decision after round 1, catalogue D2 option B): the two ids and their
  catalogue entries are declared by `story:kpi-catalogue-specified`; this story touches no ESS
  source and no generated output, and of `ess/` only its own catalogue `ess/kpi/docs.json`, whose
  bands `kpi:seed` sets. A figure id it finds it needs beyond those two is added to
  `ess/domains/kpi-docs.yaml` and `ess/kpi/docs.json` with a regeneration, and the report states it
  as a departure.

## Acceptance

Build documentation times its generated-page check and its docs build, records both, and holds both with `spindle-kpi check --job docs --lane docs`.

- `pages.yml` runs both steps under `within.sh` with `WITHIN_RECORD`, records both with
  `spindle-kpi record --from-file`, and has a step `spindle-kpi check --job docs --lane docs
  --against HEAD^1` after the provenance step, under the same `if:` as the site steps.
- `kpi/baseline/docs.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_docs.Figure`, each with its `spread` and the run ids of D1, whose bands
  `ess/kpi/docs.json` holds; the check step holds the lane (no "not held" line for `docs`).
- On the pull request, the job log shows both figures compared and passing; the report names their
  values beside the inventory figures.
- A case in `scripts/gate-scripts.adversary-test.sh` (D7) fails on a stub `pages.yml` whose site
  steps do not run under `within.sh` with `WITHIN_RECORD`, or that has no `spindle-kpi check --job
  docs --lane docs` step, and passes on this tree; under 1 s.
- `task check` passes; its test step stays within 120 s; no Rust test added runs longer than 60 s.

## Scope

Lines read at fca2e6444. Every line is **cited** or **inferred**.

- `.github/workflows/pages.yml`: `:39-41`, `:42-44`, new check step after `:48-52` — cited
- `scripts/gate-scripts.adversary-test.sh`: one case in the `pages.yml` section (D7) — inferred
- `kpi/baseline/docs.json` (new); `ess/kpi/docs.json`, the bands (D8) — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched (D8): the ESS sources and the generated projections — inferred
- Would collide with: `story:docs-page-check-cached` (`pages.yml` `:39-41`, the script; ordered
  before), `story:macos-lanes-within-budget` (the script; ordered before),
  `story:kpi-catalogue-specified` (`ess/kpi/docs.json`; ordered before), `story:kpi-ci-job-figures`
  (`pages.yml`, the script; ordered after) — cited
