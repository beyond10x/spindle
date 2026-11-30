---
format: aep.planning-md/3
id: review-result:kpi-lanes-par-r4
kind: review-result
status: active
title: Plan critic (parallel safety), round 4, on the KPI lane stories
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

Round 4, parallel safety, six lane stories read from `stories-r4/` against the base 49631a56b.

## Round-3 findings

- **Finding 1, test story and the catalogue adversary table: resolved.**
  - D9 lists lines 54-56 with their notation (`p25`, `empty`, `p25`), says the exact counts at lines 52-53 do not change, and names the order (kpi-test-figures.md:87-95).
  - Scope lists the script and lines at :135-137.
  - Acceptance gains the post-seed line, plus a red case whose message matches script line 103 (:110-113).
- **Finding 2, build: resolved.**
  - D7 edits line 57 (`p45`, which matches the table) and leaves 58-59 alone (kpi-build-figures.md:70-76).
  - Scope names the script and the order at :110-111, and acceptance :88-89.
- **Finding 3, ci-job: resolved.**
  - D9 pins `p20`, `empty` and `p37` at lines 60-62, which match the table, and lands last (kpi-ci-job-figures.md:202-208).
  - Scope names the table lines at :235-236, and acceptance :224-225.
- **Finding 4, docs: resolved.**
  - D9 edits lines 72-73 (kpi-docs-figures.md:71-76).
  - Scope names them at :109-111, and acceptance :97-99.
- **Finding 5, release option B: resolved.**
  - D9's B branch edits lines 63-71 from `p1` to `0` (kpi-release-artefact-figures.md:120-123), and scope names them at :203.
  - A new adjacency question is raised below.
- **Out-of-lane note, the release take-in placement: resolved.**
  - D10 now places the take-in inside step 3, between opening the pull request and merging it (:146-148). That matches AGENTS.md:251-254 at the base.
- **Out-of-lane note, `pages_departures`: resolved.**
  - D10 keeps the run line exactly in the shape the script requires at :695, with `WITHIN_RECORD` in the step's `env:` and the record call in a separate step (kpi-docs-figures.md:77-80). Acceptance :97-99 repeats it.
- **Round-3 open note, the shared regeneration path for a new figure id: handled in each story.**
  - Runtime, test, build, ci-job, docs and release each name the table, the `[ "$n" -eq 35 ]` check (line 89) and the enum comparison (lines 95-99). These are at kpi-runtime-figures.md:191-198, kpi-test-figures.md:80-86, kpi-build-figures.md:62-69, kpi-ci-job-figures.md:195-201, kpi-docs-figures.md:64-70 and kpi-release-artefact-figures.md:124-128. The table lines and the check line numbers match the script at 49631a56b.

## Findings

1. story:kpi-release-artefact-figures — D9's B branch edits table lines 63-71 of `scripts/kpi-catalogue.adversary-test.sh` (cited), which sit directly beside two other stories' hunks, and no edge or sentence orders it against them. `story:kpi-ci-job-figures` edits lines 60-62, so the two hunks touch lines 62 and 63. `story:kpi-docs-figures` edits lines 72-73, so the two hunks touch lines 71 and 72. The release story's only edge is to `story:kpi-ratchet-check`, and its "Would collide with" line names neither story. It is conditional on option B (the default is A), so it is a warning. Remedy, without choosing: add a `depends_on` edge with this table as its stated reason, or record in D9 that B takes the nine lines after both of those stories have merged. — kpi-release-artefact-figures.md:120-123, :203, :207 against kpi-ci-job-figures.md:205-206, kpi-docs-figures.md:74-75 and scripts/kpi-catalogue.adversary-test.sh:60-73

## Shared files with story:run-reads-cloudspec-events-environment

Its body names no files, so its surfaces are inferred. They are the `crates/spindle-cli` run and egress code, plus CHANGELOG.md. The brief's list of files stands, and I added the `test.json` count to it.

- **CHANGELOG.md:** all six lane stories add one line each, and so does the wave 50 story. This is the store convention, not a finding.
- **`crates/spindle-cli`:** no lane story edits it. Runtime only reads `processes.rs:370` (kpi-runtime-figures.md:173).
- **`kpi/baseline/test.json`:** if the wave 50 story adds tests, the exact count `test.workspace.tests` moves, and whichever story lands second takes it again. The test, runtime and build stories carry that rule (kpi-test-figures.md:54-57, kpi-runtime-figures.md:188-190, kpi-build-figures.md:59-61). The wave 50 body does not mention it. This is a gap on its side, not on the lane stories' side.
- **`Cargo.lock`:** `build.lock.packages` and `build.lock.duplicates` are exact. A dependency added in wave 50 would take the build baseline again. I cannot tell whether it adds one.

## Other collisions among the six

- **Ordered by edge and named on both sides:**
  - the table lines, in the order test (54-56), build (57), docs (72-73), then ci-job (60-62);
  - `Taskfile.yml:82-87`, `scripts/within.sh` and `crates/spindle-kpi`, test then build;
  - `pages.yml` and `scripts/gate-scripts.adversary-test.sh`, docs-page-check-cached, then docs, then ci-job;
  - `ci.yml`, macos-lanes-within-budget, then ratchet-check, then ci-job.
  - The ci-job edges to build, docs and runtime are in the graph. The edge to test is transitive, through build and docs.
- **Unordered but named:**
  - runtime and test, runtime and build: `kpi/baseline/test.json` and `Cargo.lock` (kpi-runtime-figures.md:233-236, kpi-test-figures.md:142-146).
- **Not named, contingent, not counted as a finding:**
  - Every "a figure id beyond these" fallback edits line 89 (`35`). Two stories that both depart would conflict there, and no edge orders runtime against the others.
  - A departure is stated in each report, and the case is rare, so I left it out of the verdict.
- **The release story elsewhere:**
  - Besides the table lines in finding 1, it shares only CHANGELOG.md with the other five. It alone edits `release.yml`, `scripts/release-linux-binary.adversary-test.sh` and AGENTS.md (§ Cutting a release).
  - The new `Cargo.toml` pull-request trigger (D10) means a root `Cargo.toml` dependency change in another story also runs the release workflow. D10 names that cost.

## What I read

- The brief, the six round-4 files and `par-r3.md`.
- `aep plan artifact graph` for the edges, and `show story:run-reads-cloudspec-events-environment`.
- At 49631a56b, via `git show`:
  - `scripts/kpi-catalogue.adversary-test.sh:1-125`
  - `Taskfile.yml:28-34` and `:505-530`
  - `scripts/gate-scripts.adversary-test.sh:651-705`
  - `release.yml:10-20`
  - `AGENTS.md:237-262`
  - the release adversary script's `pull_request` cases
- Surfaces placed:
  - 6 of 6 cited from the bodies, 0 inferred only and 0 unplaceable.
  - The wave 50 story's surface is inferred only.
- Acceptance reads traced to a producer inside the set: 30.
  - 29 of them are recorded by a `depends_on` edge, directly or through ratchet-check or the lane order.
  - The one not recorded is runtime's read of `kpi/baseline/test.json`, which runtime D10 states for both landing orders.
- The edges come from the store. The round-4 files carry none, so I could not check whether round 4 changed them.

## What I could not establish

- The wave 50 story's own files, and whether it adds a dependency or tests.
- Whether `ess/kpi/*.json` edits by `kpi:seed` touch a digest the `check:the_generated_types_have_no_drift` task reads. I did not read it, and it is design and acceptance territory.
- Out of lane (design): release D10 says the tag run measures the same bytes as the pull request run. It rests on `--locked`, the pinned toolchain and no `SOURCE_DATE_EPOCH`, and it names the first tag run as the proof (kpi-release-artefact-figures.md:139-145).

```findings
- file: <local path>
  line: 120
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D9's B branch edits table lines 63-71 of scripts/kpi-catalogue.adversary-test.sh, adjacent to story:kpi-ci-job-figures' hunk at lines 60-62 and story:kpi-docs-figures' hunk at lines 72-73, and no depends_on edge or sentence orders the release story against either; add an edge with the table as its reason, or state in D9 that B takes the nine lines after both have merged"
```
