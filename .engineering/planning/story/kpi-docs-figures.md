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
revision: 1
---
# Build documentation holds the time of the docs build and of the generated-page check

## Outcome

The required `Build documentation` job (`.github/workflows/pages.yml`) times two of its steps and
holds them with `spindle-kpi check --job docs` in a step after "Bind the built site to its source
commit" (`:48-52`):

| figure | step | kind | better |
|---|---|---|---|
| `docs.page_check_ms` | "Check generated pages" (`:39-41`) | sampled | lower |
| `docs.build_ms` | "Build the Docusaurus site" (`:42-44`, `npm ci` and `npm run build`) | sampled | lower |

Both are lane `docs`, job `docs`. Each step runs under `sh scripts/within.sh <bound>` with
`WITHIN_RECORD` (`story:kpi-test-figures` D1).

Lines are read at 0ee48e922 (`wave/47`).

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

- D1: `docs.page_check_ms` is set after `story:docs-page-check-cached` lands, from the step times of
  the `main` runs since then (the jobs API, `gh run view <id> --json jobs`), at least 5 runs; its
  `spread` records how many. The 499 s cold figure is not a baseline. `docs.build_ms` is set from
  the same step of the last 20 `main` runs.
- D2: bands follow `story:kpi-catalogue-specified` D5 over those runs.
- D3: the bounds of `within.sh` are 120 s for "Check generated pages" (the step budget, once cached)
  and 600 s for the docs build; the docs build is not a test and its bound only catches a hang.
- D4: the compared revision is `HEAD^1`, as in the Gate (`story:kpi-ratchet-check` D2); the job
  checks out with `fetch-depth: 2` (`pages.yml:25`).
- D5: on a planning-only change the job runs no step of the site (`if: class != planning`) and the
  check step is skipped the same way.

## Acceptance

Build documentation times its generated-page check and its docs build and holds both with `spindle-kpi check --job docs`.

- `pages.yml` runs both steps under `within.sh` with `WITHIN_RECORD` and a step `spindle-kpi check
  --job docs` after the provenance step, under the same `if:` as the site steps.
- `kpi/baseline.json` holds both figures with their `spread` and band.
- On the pull request, the job log shows both figures compared and passing; the report names their
  values beside the inventory figures.
- A case in `scripts/gate-scripts.adversary-test.sh` fails on a stub `pages.yml` whose site steps
  do not run under `within.sh` or that has no `spindle-kpi check --job docs` step, and passes on this
  tree; under 1 s.
- `task check` passes; its test step stays within 120 s; no Rust test added runs longer than 60 s.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `.github/workflows/pages.yml`: `:39-41`, `:42-44`, new check step after `:48-52` — cited
- `scripts/gate-scripts.adversary-test.sh`: one case — inferred
- `kpi/baseline.json` — cited; `CHANGELOG.md` — inferred
- Would collide with: `story:docs-page-check-cached` and `story:kpi-ci-job-figures` (both edit
  `pages.yml`), every lane story on `kpi/baseline.json` — cited

