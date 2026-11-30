---
format: aep.planning-md/3
id: story:kpi-docs-figures
kind: story
status: implemented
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
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: ess/kpi/docs.json
- confidence: cited
  path: kpi/baseline/docs.json
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
revision: 15
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T08:39:45Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":23}}}
- {from: "proposed", to: "active", at: "2026-11-30T08:39:46Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"review_outcome":23}}}
- {from: "active", to: "implemented", at: "2026-11-30T11:27:11Z", actor: "human:operator", revision: 15, decided_on: {"recorded":{"test_result":2,"review_outcome":24}}}
---
# Build documentation holds the time of the docs build and of the generated-page check

## Outcome

The required `Build documentation` job (`.github/workflows/pages.yml`) times two of its steps,
records each through `spindle-kpi record` (`story:kpi-ratchet-check`), and holds them with
`spindle-kpi check --job docs --lane docs --against HEAD^1` in a step after "Bind the built site to
its source commit" (`:51-55`):

| figure | step | kind | better |
|---|---|---|---|
| `docs.page_check_ms` | "Check generated pages" (`:41-44`) | sampled | lower |
| `docs.build_ms` | "Build the Docusaurus site" (`:45-47`, `npm ci` and `npm run build`) | sampled | lower |

Both are lane `docs`, job `docs`, declared by `story:kpi-catalogue-specified` (variants of
`spindle.kpi_docs.Figure`, entries of `ess/kpi/docs.json`, D2 option B). This story records them,
adds their values in `kpi/baseline/docs.json`, and sets their bands in `ess/kpi/docs.json` with
`task kpi:seed`. Each step runs under `sh scripts/within.sh <bound>` with
`WITHIN_RECORD` (`story:kpi-test-figures` D1); `spindle-kpi record <id> --from-file` turns the
integer it writes into a measurement, so no step writes measurement JSON.

Lines are re-read at 8b0a42925 (`wave/51`, after `story:kpi-test-figures` and wave 50), where `story:kpi-test-figures`, `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are merged or implemented.

## Why

Epic: "Docs figures: the docs build and the generated-page check's time". Measured (inventory
§ 2.1, § 3): "Check generated pages" 499 s in the last `main` run, a cold compile;
`npm run build` 38 s in one run; the job 408 s median, 557 s max over 20 `main` runs.

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: both in Build documentation — cited (`ess/kpi/docs.json`, `"job": "docs"`, and the job at `pages.yml:17-18`; no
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
- D3 (replaces the 120 s bound of revision 1, round 1 decision 11; revision 5 at 8b0a42925):
  "Check generated pages" keeps the bound `story:docs-page-check-cached` set from the cold time,
  `within.sh 660` under `timeout-minutes: 11` (`pages.yml:41-44`); this story only adds
  `WITHIN_RECORD` in that step's `env:` and a `record` step after it. The docs build runs as
  `sh scripts/within.sh 180 sh -c 'npm --prefix website ci && npm --prefix website run build'`
  (`within.sh` runs its arguments as one command, `scripts/within.sh:33`, so the `&&` chain of
  `pages.yml:47` needs the `sh -c`) under `timeout-minutes: 4`. `within.sh` does not stop a
  command at its bound (`scripts/within.sh:4-6`): the bound fails the step after the command
  ends, and the step's `timeout-minutes`, set above the bound so that the bound fails first and, with the page check's 11, within the job's 15 (`pages.yml:20`), is what ends a hang (it also covers `npm ci`, which was not measured). 38 s for `npm run build` in one run
  (inventory § 3).
- D3a (revision 5): each `WITHIN_RECORD` file lies under `${{ runner.temp }}/kpi/`
  (`docs.page_check_ms`, `docs.build_ms`), which starts empty in every job, so no file of an
  earlier run is read; `target/` is restored by the Rust cache (`pages.yml:39`) and is not used.
- D4: the compared revision is `HEAD^1`, as in the Gate (`story:kpi-ratchet-check` D2); the job
  checks out with `fetch-depth: 2` (`pages.yml:25`).
- D5: on a planning-only change the job runs no step of the site, and the `record` and `check`
  steps carry exactly `if: steps.paths.outputs.class != 'planning'`, as `pages_departures`
  requires of every step that runs `cargo` (`scripts/gate-scripts.adversary-test.sh:701-704`,
  `:726-727`). The `check` step runs `cargo run -q --locked -p spindle-kpi -- check --job docs
  --lane docs --against HEAD^1` directly, as `release.yml:738` does; the job installs no `task`.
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
  `ess/domains/kpi-docs.yaml` and `ess/kpi/docs.json` with a regeneration, and to the table of
  `scripts/kpi-catalogue.adversary-test.sh`, whose count check (`[ "$n" -eq 37 ]`, line 91) and
  per-lane enum comparison (lines 97-101) move with it; the report states it as a departure.
- D9 (round 3, coordinator's decision; `story:kpi-test-figures` D9): `check:kpi-catalogue-adversary`
  in `task check` compares `ess/kpi/docs.json` with the table in
  `scripts/kpi-catalogue.adversary-test.sh` (compared at line 104), which holds both figures as
  `empty` (lines 74-75). In the same change as the seed, this story edits lines 74-75 to the
  tolerances `kpi:seed` wrote. It lands after `story:kpi-test-figures` (`depends_on`) and before
  `story:kpi-ci-job-figures`, which edits lines 62-64. `story:kpi-build-figures` runs beside it in
  wave 52 and edits line 59 of the same table, 14 lines above with lines 60-73 of other lanes
  between, so the two hunks merge without a conflict; the merge into the wave runs
  `check:kpi-catalogue-adversary` after both.
- D10 (round 3, out-of-lane note): `pages_departures` in `scripts/gate-scripts.adversary-test.sh`
  (`:731`) requires the "Check generated pages" `run:` line to be exactly `sh scripts/within.sh <n>
  cargo run --locked -p spindle-docs -- generate --check`. That line stays as it is:
  `WITHIN_RECORD` is set in the step's `env:`, and the `record` call is a separate step after it.

## Acceptance

Build documentation times its generated-page check and its docs build, records both, and holds both with `spindle-kpi check --job docs --lane docs`.

- `pages.yml` runs both steps under `within.sh` with `WITHIN_RECORD`, records both with
  `spindle-kpi record --from-file`, and has a step `spindle-kpi check --job docs --lane docs
  --against HEAD^1` after the provenance step, under the same `if:` as the site steps.
- The docs build step runs `within.sh 180 sh -c '…'` under `timeout-minutes: 4`, and both `WITHIN_RECORD`
  files lie under `${{ runner.temp }}/kpi/` (D3, D3a); the adversary case of D7 fails on a copy of
  `pages.yml` without that `timeout-minutes`.
- `kpi/baseline/docs.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_docs.Figure`, each with its `spread` and the run ids of D1, whose bands
  `ess/kpi/docs.json` holds; the check step holds the lane (no "not held" line for `docs`).
- On the pull request, the job log shows both figures compared and passing; the report names their
  values beside the inventory figures.
- A case in `scripts/gate-scripts.adversary-test.sh` (D7) fails on a stub `pages.yml` whose site
  steps do not run under `within.sh` with `WITHIN_RECORD`, or that has no `spindle-kpi check --job
  docs --lane docs` step, and passes on this tree; under 1 s.
- After the seed, lines 74-75 of the table in `scripts/kpi-catalogue.adversary-test.sh` carry the
  tolerances `ess/kpi/docs.json` holds and `task check:kpi-catalogue-adversary` passes; the
  existing `pages_departures` case still passes on the changed `pages.yml` (D10).
- `task check` passes; its test step stays within 120 s; no Rust test added runs longer than 60 s.

## Scope

Derived 2026-11-30 by `story-scoper`, lines read at 8b0a42925 (`wave/51`, after
`story:kpi-test-figures` and wave 50). Every line is **cited** (read from the story or the tree) or
**inferred** (a reading that could be wrong).

- **Primary surface:** `.github/workflows/pages.yml`, job Build documentation (`:17-64`) — cited
- **Files:** `.github/workflows/pages.yml` `:41-44` (`env: WITHIN_RECORD` only; the `run:` line
  stays), `:45-47` (under `within.sh 180`), a `record` step after each, and the `check` step
  between `:51-55` and the upload step `:56` — cited
- **Files:** `ess/kpi/docs.json`, both tolerances `{}` → `percent` by `kpi:seed`;
  `kpi/baseline/docs.json` (new) — cited
- **Files:** `scripts/kpi-catalogue.adversary-test.sh` lines 74-75 (`empty` → `pN`); lines 56-58
  already edited by `story:kpi-test-figures`; lines 62-64 edited later by `story:kpi-ci-job-figures`
  — cited
- **Files:** `scripts/gate-scripts.adversary-test.sh`, one case in the `pages.yml` section
  (`:645-887`) beside `pages_departures` (`:659`, within regex `:731`) — cited (D7), place inferred
- **Symbols:** `WITHIN_RECORD` (`scripts/within.sh:39-43`), `spindle-kpi record --from-file`
  (`crates/spindle-kpi/src/main.rs:35-37`), `spindle-kpi check --job docs --lane docs`
  (`main.rs:47-65`), `task kpi:seed` (`Taskfile.yml:545-550`) — cited; read only, none changed
- **Files (D3):** `timeout-minutes: 4` on "Build the Docusaurus site" and `sh -c` around its `&&`
  chain — cited (`scripts/within.sh:4-6`, `:33`)
- **Files (D3a):** each `WITHIN_RECORD` file under `${{ runner.temp }}/kpi/`, which starts empty in
  every job — decided
- **Documents:** `CHANGELOG.md` one line — inferred
- **Not touched (D8):** `scripts/within.sh`, `crates/spindle-kpi`, `Taskfile.yml`, the ESS sources and
  generated projections — cited for `within.sh` and `spindle-kpi` (landed), inferred for the rest
- **Confidence:** high — the story names each step and line, and every cited line was re-read at
  8b0a42925
- **Would collide with:** any unit touching `pages.yml`'s Build documentation job, the `pages.yml`
  section of `scripts/gate-scripts.adversary-test.sh`, the table of
  `scripts/kpi-catalogue.adversary-test.sh`, or `ess/kpi/docs.json` — cited
- **Safety fact:** `pages_departures` accepts new steps only when each step that runs `cargo` carries
  exactly `if: steps.paths.outputs.class != 'planning'`, and the page check's `run:` line is
  unchanged (`scripts/gate-scripts.adversary-test.sh:701-704`, `:726-731`) — step 2, unproven

## Delivered

Wave 52, unit U2, merged into wave/52 at 45cdbafd8 (unit 6e895b7fb, adversary merge cf18be842 of 5d5863669, round 2 1d1302bbe). Build documentation in `.github/workflows/pages.yml` compiles the page generator in its own untimed step, records the time of the generated-page check and of the docs build (`npm ci` and `npm run build` under `within.sh 180` with `timeout-minutes: 4`) into record files under the runner's temporary directory, and holds them with `spindle-kpi check --job docs --lane docs` against `kpi/baseline/docs.json`: the page check at 67 ms, a band of 1669 %, from 15 runs (46303995099 to 46382346208; min 49, max 185), and the docs build at 28000 ms, a band of 175 %, from 44 runs (46239153843 to 46382346208; min 19000, max 76000), both under `approval-record:wave52-approval`.

The adversary found two red cases: a cold Rust cache made the page check fail as worse, and the cache step saves only on success, so every later run stayed cold and red; and both bands sat on the extremes of a seed read in whole seconds, so a run inside the seed's own spread could fail. Round 2 compiles the generator in an untimed step before the check and re-seeds both figures from the record files' millisecond resolution.

Changed from the plan, during the wave:

- The page check now times the run of the built generator alone; its bound moved from 660 s to 60 s with `timeout-minutes: 1`, and the untimed generator step has `timeout-minutes: 11`. The step timeouts of the job sum to 16 minutes against the job's 15.
- Both bands are wider than the catalogue's first figures and are recorded under `approval-record:wave52-approval`; each band reaches 1 s above its seed's maximum (1185 ms and 77000 ms).
- `pages_departures` in `scripts/gate-scripts.adversary-test.sh` lists the new steps.
