---
format: aep.planning-md/3
id: review-result:kpi-lanes-sco-r3
kind: review-result
status: active
title: Plan critic (scope), round 3, on the KPI lane stories
relations:
- reviews: story:kpi-runtime-figures
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-ci-job-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-release-artefact-figures
revision: 1
---
approve

Round-2 findings, one by one:

- sco-r2, release D3 compared with `--against none`: **resolved**.
  - `kpi-release-artefact-figures.md:67-75` (D3) has the `kpi` job compare against the previous release tag, and `:29` carries it into the Outcome.
  - The rule `baseline-worse-without-decision` then holds `kpi/baseline/artefact.json`, which no other step does.
  - `crates/spindle-kpi/src/rules.rs:155-160` resolves any revision, and `:164-167` is the `none` path that is gone.
  - `release.yml:53-58` (`fetch-depth: 0`, `fetch-tags: true`) is the checkout D3 copies.
  - The acceptance cases at `:135` fail on `--against none` and on a checkout that fetches no tags.
- acc-r2, the image size was recorded only off a pull request (`release.yml:574,582`): **resolved**.
  - D4 (`:76-83`) puts the size in `image-size-<target>` on every event.
  - The acceptance cases at `:134-135` fail an event-conditioned size step.
- des-r2, the first run was said to fail `missing`, and nothing uploaded measurements for `kpi:take`: **resolved**.
  - D5 (`:84-90`) says the first run passes "not held" and the `kpi` job uploads `kpi-measured` on every event.
  - `Outcome :30` and the acceptance at `:136,142-143` carry it.
  - This matches the not-held path at `rules.rs:187-214` and `Taskfile.yml:514`, where `kpi:take` takes `MEASURED`.
- par-r2: approve with no findings. The six round-2 parallel-safety items still hold.
  - The `kpi-docs-figures` edges to the two earlier stories and their disjoint regions are unchanged (`kpi-docs-figures.md:61-63`, `:97-100`).
  - `kpi-ci-job-figures.md:111-114` is unchanged.
  - Neither round-3 edit (D10, the 180 s docs bound) touches those regions.

Round-3 changes against the parent:

- **Release D10** is traceable to the epic's "checked in the release workflow before it publishes" and to epic D4, "a release follows each wave" (`.engineering/planning/epic/kpi-ratchet.md:44-48`, `:74-77`).
  - The `pull_request` paths gain `Cargo.toml` and `kpi/baseline/artefact.json`, and the release pull request takes the sizes in before the tag.
  - It changes no required check, ruleset or policy: `release.yml` is not among the Gate, macOS and Build documentation jobs the epic names.
  - The exact-figure rule at `rules.rs:287` is cited correctly.
  - `AGENTS.md` and `release.yml` are in Scope (`kpi-release-artefact-figures.md:157,163`).
  - No other story claims the release-procedure edit.
- **Docs bound 180 s**: this is the docs story's own bound, and no other story or epic promise claims the docs-build bound (`kpi-docs-figures.md:51-53`).
  - The epic's macOS bound (D3) is a different job.
- **Test D4, seed runs file as a scratch helper** (`kpi-test-figures.md:64-67`): it adds no committed tool and no promise. `Taskfile.yml:521-526` reads the file as `RUNS`.

Coverage: the epic (revision 8) holds 40 promises. 24 fall to the six lane stories and all 24 trace to exactly one of them.

- The 24 are:
  - runtime figures: 5
  - test figures: 5
  - build figures: 3
  - CI wall time: 1
  - artefact figures: 3, plus checked before publish: 1
  - docs figures: 2
  - wall-clock baseline seeded in the change: 1
  - D2 bands: 1
  - each step holds its own lanes: 1
  - no required-check change: 1
- The other 16 belong to the four stories implemented at 49631a56b: the domain and lane enums, the six catalogues, the recorder and checker, and the macOS and page-check bounds. All 16 are present in the tree (`ess/kpi/{artefact,build,ci,docs,runtime,test}.json`, `crates/spindle-kpi/src/`, `Taskfile.yml:497-526`, `.github/workflows/ci.yml:17`).
- No gap.
- No reach beyond the parent.
- Two stories claiming one outcome: none. Both `test.workspace.tests` retakes are named as the later story taking the count, not as a second claim (`kpi-runtime-figures.md:71-73`, `kpi-build-figures.md:60-61`).
- Narrowed without a record: none.
- Round-2 narrowings still hold and are named in the bodies:
  - artefact sizes at 1 %
  - docs and CI bands from at least 5 runs
  - PostgreSQL job not required
  - Security and privacy job uncovered
  - notes envelopes not declared
  - per-command figures as totals plus `commands`

Files the lane stories share with `story:run-reads-cloudspec-events-environment` (wave 50):

- `CHANGELOG.md`: all six stories, one line each under `### Added` (the store convention); that story is expected to edit it too.
- `kpi/baseline/test.json`:
  - It is created by `kpi-test-figures` and edited by `kpi-runtime-figures` and `kpi-build-figures`.
  - The wave-50 story adds tests in `crates/spindle-cli`. Once `kpi-test-figures` has landed, it must take the new `test.workspace.tests` count in the same change (`kpi-test-figures.md:54-57`).
- `Cargo.lock`:
  - `kpi-runtime-figures` (dev-dependencies, `:108`) and `kpi-test-figures` (an optional XML dependency, `:77-79`) edit it.
  - The wave-50 story shares it only if it adds a dependency.
  - That would also move `build.lock.packages`, so the later change takes the count in.
- No lane story edits `crates/spindle-cli`. `kpi-runtime-figures.md:56` only reads `crates/spindle-cli/tests/spindle-cli/processes.rs:370`.

What I read: 8 artifacts — `aep plan artifact show epic:kpi-ratchet` and `show story:run-reads-cloudspec-events-environment` (one story's files, read as the round-3 text), plus the six round-3 story files; the four round-2 verdicts and the brief. The tree at 49631a56b: `release.yml` (`:13-17`, `:53-58`, `:446`, `:492`, `:544`, `:573-585`), `ci.yml:17,146`, `pages.yml:18-56`, `Taskfile.yml:1-25,80-95,200-226,497-526`, `rules.rs:150-225,270-292`, `AGENTS.md:225-275`, `ess/kpi/artefact.json`. `aep plan artifact graph` printed only its first 60 lines, so I did not check the graph for another artifact claiming a figure; I rely on the round-2 graph check and the epic's own text.

What I could not establish:

- Out of lane (design): D10 puts the take-in "between steps 2 and 3" of AGENTS.md § Cutting a release.
  - The measuring run exists only after the pull request is opened, which is inside step 3 (`AGENTS.md:253-255`).
  - The step belongs between opening the pull request and merging it.
- Out of lane (design): a worse artefact value taken in at every release needs a decision id for `baseline-worse-without-decision`, since sizes grow about 0.14 % per release (D1, `:60-62`). Whether a standing decision id covers that is not stated.
- Out of lane (acceptance): the `--bytes-of` target when `build` uploads archives (`:78-79`) was not traced to the binary inside the archive.
- The release workflow now runs the full build matrix on every pull request that touches the root `Cargo.toml`. D10 records this as the cost (`:120-122`). It is a CI cost, not a promise the epic makes.

```findings
[]
```
