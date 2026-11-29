---
format: aep.planning-md/3
id: review-result:wave47-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision

story:kpi-release-artefact-figures — D3 runs the artefact check with `--against none` on the ground that "the Gate of the change that edited the baseline held that rule", but the Gate holds only job `gate` and lanes `runtime,test,build` and the release workflow runs on a pull request only for `release.yml`, `scripts/release-linux-binary.sh` and `Containerfile`, so no item holds the epic rule "a baseline made worse against `main` without a decision id" for `kpi/baseline/artefact.json`; either the `kpi` job compares against the previous release tag, or the body records the artefact lane as not held by that rule — .engineering/planning/story/kpi-release-artefact-figures.md:78-79 against .engineering/planning/story/kpi-ratchet-check.md:43,62-63, .github/workflows/release.yml:13-17 and .engineering/planning/epic/kpi-ratchet.md:31-33

## Round-1 findings

- Finding 1 (catalogue, blocker): resolved. kpi-catalogue-specified now declares each of the 35 figures as a variant of `spindle.kpi_<lane>.Figure` in six lane domains, with lane, job, unit, `better`, kind, `measured_by` and tolerance in `ess/kpi/<lane>.json`, which validates as `spindle.kpi.KpiCatalogue` (story :43-50, :68-96, D2 :130-140). The epic Outcome :14-26 was amended to this shape.
- Finding 2 (compile units): resolved. kpi-build-figures D2 (:23 Outcome note, D2) records the dropped figure and why; epic :41-43 amended.
- Finding 3 (stripped binary): resolved. kpi-release-artefact-figures D7 names the unstripped published binary `published_binary_bytes`; epic :46-48 amended.

## Known departures, judged

- Artefact sizes `exact` with `percent: 1` against epic D2 (:69) and Outcome :19-20: recorded in kpi-release-artefact-figures D1 with option B and carried into the catalogue table. Same judgement as round 1, not a finding.
- Docs page-check and CI wall bands from runs after the dependent stories merged, at least 5, instead of the last 20 `main` runs (kpi-docs-figures D1, kpi-ci-job-figures D2): named with the reason. Not a finding.
- PostgreSQL figure in a non-required job (kpi-test-figures D5), Security and privacy job not covered (kpi-ci-job-figures D4), notes envelopes not declared (kpi-runtime-figures D4), per-command figures as totals plus `commands` (D6), wall time from the first step (kpi-ci-job-figures D1): named. Not findings.
- kpi-gate-binary-figure archived and epic D4 states the Gate builds no release binary, with "a release follows each wave" as its premise: the premise holds in the history (`git log --first-parent origin/main`: release/0.33.0 to release/0.40.0 each follow a wave merge). Not a finding.

## Coverage

Promises extracted from epic:kpi-ratchet (revision 6) before reading the stories: 40 (shared domain and its types; six lane enums in their own files; six catalogues validating; per-lane baselines validating; declared before measured; later figure in one change; one recorder with commit and run; six check rules; each step holds its own job and lanes; runs in Gate, macOS, Build documentation, task check; no required-check change; 6 runtime figure groups on two workloads; 5 test figures; 3 build figures; CI wall per required job; binary per target, image per platform, UI bundle, checked before publish; 2 docs figures; wall-clock baseline seeded in its change; D1 generated, drift-checked, ratchet/1 names; D2 bands; D3 macOS bounds; D3 page check cached; D4 lane stories touch no ESS source). Traced to an item: 40. Narrowed without a correct record: 1 (the finding above: the baseline-worse rule for the artefact lane). Reach beyond the parent: none (catalogue D9 one line in docs/design/spindle.md states the epic exclusion; `crates/spindle-kpi-api` serves epic D1). Two items claiming one outcome: none (catalogue declares and sets starting bands, lane stories record, take and seed; `WITHIN_RECORD` only in kpi-test-figures; lane filter only in kpi-ratchet-check).

## What I read

12 artifacts: `aep plan artifact show epic:kpi-ratchet` first, then `show` for the 10 live stories and the archived kpi-gate-binary-figure; `aep plan artifact graph` (11 decomposes edges, no other artifact claims a figure); `git diff fca2e6444 6778c5565` of the epic; release.yml :1-20; scripts/changed-paths.sh `class_of` (`kpi/` is class `code`); AGENTS.md § Cutting a release; first-parent history of origin/main.

## What I could not establish

- Out of lane (design): the PostgreSQL job runs `check:kpi JOB=postgres LANES=test` with the task default `--against main` then `origin/main`, while only the Gate step sets `KPI_AGAINST: HEAD^1` (kpi-ratchet-check D2); whether that job checkout holds `origin/main` is not stated.
- Out of lane (parallel safety): catalogue D2 lets a lane story add an id and regenerate, which would rewrite the shared generated projections from lane stories planned beside each other.

```findings
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 78
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D3 runs the artefact check with --against none on the ground that the Gate of the change that edited the baseline held that rule, but the Gate holds only job gate and lanes runtime,test,build and the release workflow runs on a pull request only for release.yml, scripts/release-linux-binary.sh and Containerfile, so no item holds the epic rule a baseline made worse against main without a decision id for kpi/baseline/artefact.json; either the kpi job compares against the previous release tag, or the body records the artefact lane as not held by that rule"
```
