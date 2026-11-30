---
format: aep.planning-md/3
id: review-result:kpi-lanes-par-r3
kind: review-result
status: active
title: Plan critic (parallel safety), round 3, on the KPI lane stories
relations:
- reviews: story:kpi-runtime-figures
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-ci-job-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-release-artefact-figures
revision: 1
---
needs-revision

Round 3, parallel safety, six lane stories at 49631a56b.

## Round-2 findings

- **acc-r2, release image figures missing on a pull request: resolved.**
  - `image-size-<target>` is now written and uploaded on every event (kpi-release-artefact-figures.md:24-25, D4 :76-83).
  - The acceptance has the matching red cases and the pull-request comparison of all nine figures (:134-135, :142-146).
  - release.yml :492, :574 and :582 match what D4 says.
- **des-r2, first run `missing` and measurements not uploaded: resolved.**
  - D5 now says the first run is "not held" and passes (:84-90).
  - The `kpi` job uploads `kpi-measured` on every event (:30).
  - `kpi:take` takes `MEASURED` and `COMMIT` (Taskfile.yml:513-519), so the take-in reads the downloaded artifact.
- **sco-r2, `--against none` with no rule holder: resolved.**
  - D3 compares against the previous release tag (:67-75).
  - The acceptance refuses `--against none` (:135-136).
- **par-r2 had no finding.** Its two open notes:
  - The place of the catalogue's new fixture task is now implemented (Taskfile.yml:30-31).
  - CHANGELOG.md stays the store convention.
- **Out-of-lane notes from round 2:**
  - test D5 now names `KPI_AGAINST` (`ci.yml:17`) and `fetch-depth: 2` (`ci.yml:146`); both checked.
  - The runtime and test sharing of `kpi/baseline/test.json` is named on both sides (kpi-runtime-figures.md:71-73, :113-116; kpi-test-figures.md:125-129).
  - The shared regeneration path for a new figure id is not resolved. All six bodies keep it (runtime :74-78, test :80-85, build :62-67, ci-job :77-82, docs :64-69, release :101-106). It is contingent and does not set the verdict. Findings 1 to 4 below cover the same file.

## Findings

1. story:kpi-test-figures — `task kpi:seed` rewrites the tolerances in `ess/kpi/test.json` (D8), and `task check` runs `check:kpi-catalogue-adversary`. That script compares each catalogue line, tolerance included, with the 35-line table in `scripts/kpi-catalogue.adversary-test.sh`. Test's sampled lines are :54-56 (:54 is `p25`, :55 is `empty`), compared at :102. Changing them without editing the script turns the Gate red (cited). story:kpi-build-figures (:57), story:kpi-ci-job-figures (:60-62) and story:kpi-docs-figures (:72-73) edit the same table. Their edges order them test, then build, then ci-job, and test, then docs, then ci-job, but no body names the script. Remedy: list the script and the lines in scope with those edges as the stated reason, or split the surface so the table no longer holds tolerances. — kpi-test-figures.md:118-120 against scripts/kpi-catalogue.adversary-test.sh:38-74,102 and Taskfile.yml:31,492-495
2. story:kpi-build-figures — same collision: the seed of `build.gate.test_build_ms` rewrites `ess/kpi/build.json` (D6), which the table at :57 must follow. Build's `:57` is adjacent to test's `:56`, so the two hunks can conflict. The script is not in scope (cited). Remedy as in 1. — kpi-build-figures.md:98 against scripts/kpi-catalogue.adversary-test.sh:57,102
3. story:kpi-ci-job-figures — same collision: three sampled figures are seeded into `ess/kpi/ci.json` (D8), and the table lines :60-62 must follow. Scope says it does not touch the script's table and lists the script only for the workflow case (cited). Remedy as in 1. — kpi-ci-job-figures.md:106-107 against scripts/kpi-catalogue.adversary-test.sh:60-62,102
4. story:kpi-docs-figures — same collision: both docs figures are `empty` in the table (:72-73), and the seed gives them a percent in `ess/kpi/docs.json` (D8). Scope lists only the pages.yml section of `scripts/gate-scripts.adversary-test.sh` (cited). Remedy as in 1. — kpi-docs-figures.md:93-94 against scripts/kpi-catalogue.adversary-test.sh:72-73,102
5. story:kpi-release-artefact-figures — D9 option B sets the nine artefact tolerances to 0 in `ess/kpi/artefact.json`, which breaks table lines :63-71 (`p1`) the same way. The scope says "no catalogue" and omits the script. Conditional on option B, so a warning (cited). Remedy: name the script in D9's B branch. — kpi-release-artefact-figures.md:103-105 against scripts/kpi-catalogue.adversary-test.sh:63-71

## Shared files with story:run-reads-cloudspec-events-environment

Its body names no files. Its surfaces are inferred from the body as the spindle-cli run and egress code (`crates/spindle-cli/src/{cli,cloudspec,egress}.rs`) and CHANGELOG.md.

- **CHANGELOG.md:** all six lane stories add one line each, and so does the wave 50 story. That is the store convention and I did not count it as a finding.
- **`kpi/baseline/test.json` through `test.workspace.tests`:** the wave 50 story adds tests, and that count is exact.
  - Under kpi-test-figures D3 (:54-57), whichever of the two lands second takes the count again.
  - The wave 50 body does not know this.
  - The test, runtime and build stories carry the rule (D3, D10, D5).
- **No `crates/spindle-cli` file is edited by any lane story.** The runtime story only reads `crates/spindle-cli/tests/spindle-cli/processes.rs:370` (checked at 49631a56b).
- **Cargo.lock:** it would collide only if wave 50 adds a dependency. I cannot tell.

## Other collisions among the six

- **Ordered by edge and named on both sides:**
  - `Taskfile.yml:82-87`, `scripts/within.sh` and `crates/spindle-kpi/{src/main.rs,tests}` (test, then build).
  - `pages.yml` and `scripts/gate-scripts.adversary-test.sh` (docs-page, then docs, then ci-job).
  - `ci.yml` (macos, ratchet-check, ci-job).
- **Unordered but named:**
  - runtime x test: `kpi/baseline/test.json` and Cargo.lock.
  - runtime x build: `kpi/baseline/test.json`.
  - The release story shares no file with the other five except CHANGELOG.md.

## What I read

- Six round-3 files and the four round-2 verdicts, plus `aep plan artifact graph`, `relations` and `show story:run-reads-cloudspec-events-environment`.
- At 49631a56b I read Taskfile.yml, ci.yml, pages.yml, release.yml, `scripts/{within.sh,gate-scripts.adversary-test.sh,kpi-catalogue.adversary-test.sh}`, `ess/kpi/*.json`, the Cargo.toml files of spindle-kpi, spindle-host and spindle-kernel, rules.rs:270-292, AGENTS.md:225-262, and the runtime and telemetry line references.
- The tree's HEAD is 7013ba669, so I read everything through `git show 49631a56b:`.
- Edges come from the store; the files carry none, so I could not check whether round 3 changed them.
- Surfaces:
  - 6 cited (every body cites paths).
  - 0 inferred-only.
  - 0 unplaceable.
- Acceptance reads traced to a producer in the set: 28. 27 are recorded by a `depends_on` edge, directly or through ratchet-check to catalogue. The one not recorded is runtime's read of `kpi/baseline/test.json`. Runtime D10 states it for both landing orders, so I did not count it as a finding.

## What I could not establish

- The wave 50 story's own surface (see above).
- Whether a `figures` module in `spindle-host` collides with anything in the wave 50 story's tests. It uses only the in-process channel, and nothing in the wave 50 body suggests it touches `spindle-host`.
- Out of lane (design/acceptance), kpi-release-artefact-figures.md:120: D10 puts the take-in "between steps 2 and 3" of AGENTS.md § Cutting a release. The measurements it takes exist only after step 3 pushes the branch and opens the pull request (AGENTS.md:251-254), so the placement cannot hold.
- Out of lane (design): `pages_departures` in `scripts/gate-scripts.adversary-test.sh:695` requires the "Check generated pages" run line to be exactly `sh scripts/within.sh <n> cargo run … generate --check`. Docs D3 adds `WITHIN_RECORD` and a record call, and the body does not say whether the line stays that shape.

```findings
- file: <local path>
  line: 118
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "task kpi:seed rewrites the tolerances in ess/kpi/test.json (D8) while task check runs check:kpi-catalogue-adversary, which compares every catalogue line with the table in scripts/kpi-catalogue.adversary-test.sh (lines 54-56, compared at 102), so the change turns the Gate red unless it edits that script; story:kpi-build-figures (57), story:kpi-ci-job-figures (60-62) and story:kpi-docs-figures (72-73) edit the same table and no body names the script; list the script in scope with the order edges as the reason, or split the surface"
- file: <local path>
  line: 98
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the seed of build.gate.test_build_ms rewrites the tolerance in ess/kpi/build.json (D6) while scripts/kpi-catalogue.adversary-test.sh holds that figure in its table at line 57, adjacent to story:kpi-test-figures' line 56, and compares it at 102 inside task check; the script is not in scope; list it with the order edge as the reason, or split the surface"
- file: <local path>
  line: 107
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the seed of the three ci figures rewrites ess/kpi/ci.json (D8) while scripts/kpi-catalogue.adversary-test.sh holds their tolerances in table lines 60-62 and compares them at 102 inside task check; scope names the script only for the workflow case, not for the table; list the table lines with the order edges as the reason, or split the surface"
- file: <local path>
  line: 94
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the seed of docs.page_check_ms and docs.build_ms rewrites ess/kpi/docs.json (D8) while scripts/kpi-catalogue.adversary-test.sh holds both as empty in table lines 72-73 and compares them at 102 inside task check; scope lists only the pages.yml section of scripts/gate-scripts.adversary-test.sh; list the table lines with the order edges as the reason, or split the surface"
- file: <local path>
  line: 103
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D9 option B sets the nine artefact tolerances to 0 in ess/kpi/artefact.json, which breaks table lines 63-71 (p1) of scripts/kpi-catalogue.adversary-test.sh compared at 102 inside task check; the scope says no catalogue and omits the script; name the script in D9's B branch"
```
