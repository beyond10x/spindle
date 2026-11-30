---
format: aep.planning-md/3
id: review-result:kpi-lanes-des-r4
kind: review-result
status: active
title: Plan critic (design), round 4, on the KPI lane stories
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

kpi-release-artefact-figures — D8 skips the build, every record and every check when `kpi/baseline/artefact.json` is missing, but D5 and the acceptance need that first run (crate present, baseline absent) to record and upload all nine figures as `kpi-measured` for the take-in, so this story's own pull request produces nothing to take in; the guard must skip only on the missing `crates/spindle-kpi/Cargo.toml` and leave a missing baseline to `spindle-kpi check`, which prints "not held" (`rules.rs:214-217`) — .engineering/planning/story/kpi-release-artefact-figures.md:103-108 against :87-94 and :179-181

kpi-release-artefact-figures — D11 makes every backfill read `kpi/baseline/artefact.json` from `$GITHUB_SHA` (main) over the tag's own copy, but only the recovery of a tag red on `kpi` needs that, so a backfill of any earlier tag that has the `kpi` job holds its smaller sizes against main's newer baseline and fails `improved-not-taken` (`rules.rs:287`, exact, any shrink); the body must say when main's copy replaces the tag's (for example only for the newest release tag, or on a dispatch input) and that the D8 guard tests the tag's own tree — .engineering/planning/story/kpi-release-artefact-figures.md:114-117 against :103-108

## Round-3 findings

- design, kpi-test-figures D4 (adversary table): resolved. D9 edits lines 54-56 with the seed (kpi-test-figures.md:87-95) and acceptance :110-113 shows the failure. The tree's table agrees: `test.workspace.step_ms` p25, `slowest_ms` empty, `postgres.run_ms` p25 at `scripts/kpi-catalogue.adversary-test.sh:54-56`; the exact counts at :52-53 stay `0`.
- design, kpi-build-figures D3: resolved. D7 edits line 57 (`p45`, kpi-build-figures.md:70-76), scope :110-111, acceptance :88-89. Lines 58-59 stay `0`.
- design, kpi-ci-job-figures D2: resolved. D9 edits lines 60-62 (`p20`, `empty`, `p37`, kpi-ci-job-figures.md:84-90), scope :117-118, acceptance :106-107. The table matches the tree at lines 60-62.
- design, kpi-docs-figures D1/D2: resolved. D9 edits lines 72-73 (kpi-docs-figures.md:71-76), scope :109-111, acceptance :97-99. Both lines are `empty` in the table.
- The order of those edits follows the store's `depends_on` edges. build and docs each point at test (`story:kpi-build-figures` and `story:kpi-docs-figures` to `story:kpi-test-figures`). ci-job points at build, docs and runtime. No cycle.
- design, release D8 (backfill of an older tag fails `kpi`): partly resolved. The missing-crate leg is resolved: D8 prints the line and passes without building (kpi-release-artefact-figures.md:103-108) and has adversary cases (:166-171). The missing-baseline leg is the first finding above.
- design, release D10 (`SOURCE_DATE_EPOCH` ground): resolved. D10 cites the real ground (same tree, `--locked` at `release.yml:318`, pinned toolchain) and says `:446` is the SBOM step and `:544` the image build. The first tag run is the proof, with `x86_64-unknown-linux-gnu` `published_binary_bytes` named side by side (kpi-release-artefact-figures.md:139-145; `release.yml:306-330`, `:446`, `:544` confirmed).
- Round-4 items checked against the tree:
  - The `[ "$n" -eq 35 ]` check is at line 89, the enum comparison at lines 95-99 and the table compare at line 102. All six "a figure id beyond these" fallbacks name them (runtime D11 :74-81, test D8 :80-86, build D6 :62-69, ci-job D8 :77-83, docs D8 :64-70, release D9 :118-128).
  - Release D9 B names lines 63-71 (`p1` to `0`), which match the table.
  - docs D10: `pages_departures` requires the exact run-line shape (`scripts/gate-scripts.adversary-test.sh`, awk regex near `:695`).
    - An `env:` entry is not read by the awk.
    - A separate record step runs `cargo`, so it must carry the planning `if:`, which D5 gives it.
  - release D4: the archive member `b10x-spindle-<version>-<target>/b10x-spindle` matches `release.yml:398`. `--bytes-of` takes files or a directory (`crates/spindle-kpi/src/main.rs`).
  - release D5: `--lane artefact`, `--measured`, `--commit` and `--job` exist on `check` and `take`. `kpi:take` defaults to `runtime,test,build` (`Taskfile.yml:516`), so `LANES=artefact` is required.

## Files shared with story:run-reads-cloudspec-events-environment (wave 50)

- `CHANGELOG.md`: all six lane stories, one line each.
- `kpi/baseline/test.json`: run-reads adds tests, so after `story:kpi-test-figures` the exact `test.workspace.tests` is `improved-not-taken` until a later change takes the count. runtime D10 and build D5 already say this.
- `Cargo.lock`: shared only if run-reads adds a dependency, which moves `build.lock.packages` and `build.lock.duplicates` (`story:kpi-build-figures`) and the dev-dependency entries of `story:kpi-runtime-figures` and `story:kpi-test-figures`.
- `.github/workflows/release.yml` and `AGENTS.md` (release story): run-reads does not name either.
- No lane story edits `crates/spindle-cli` run or egress code. runtime D4 only mirrors `crates/spindle-cli/tests/spindle-cli/processes.rs:370`.

## What I read

I read 6 story files whole, the 4 round-3 verdicts and the brief. From the store I read `story:run-reads-cloudspec-events-environment` and ran `aep plan artifact graph` and `validate` (valid) in the wave-49 tree. From the tree at 49631a56b I read `scripts/kpi-catalogue.adversary-test.sh` whole, `pages.yml` whole, `release.yml` in parts, the `Taskfile.yml` kpi tasks, `spindle-kpi` `main.rs`, `baseline.rs` seed and `rules.rs` check, `ess/kpi/test.json`, and `AGENTS.md:230-270`.

I walked about 28 edges (the six `depends_on` chains among the lane stories, edges to `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached`, 6 `decomposes`, 6 `serves`) and went outside the set. No cycle. The longest chain is ratchet-check, test, build, ci-job. Runtime and release hang off ratchet-check alone, so it is not a queue.

I traced about 24 acceptance reads of state another story in the set produces. 22 have a `depends_on` edge, directly or through test or build. The other two are the exact `test.workspace.tests` count and the `Cargo.lock` entries, which have no edge by design. The cut is by lane, each lane end to end, so no horizontal slice.

## What I could not establish

- Out of lane (acceptance): D11 says the values are taken into main by a pull request but not from which run. If they come from the red tag run, the pull request's own `kpi` job then measures main's bytes, not the tag's, and its release run can go red; that run is not a required check.
- Out of lane (acceptance): a later re-seed (test D6, ci-job D5) also rewrites the catalogue tolerance, so it must edit the table line in the same change. Only the Gate's red diff says so. Likewise a first seed whose band is wider than the catalogue's starting band is refused without `AUTHORIZED_BY` (`baseline.rs:258-267`), and the lane bodies do not say so.
- Out of lane (parallel safety): four lane stories edit one script's heredoc on separate lines, ordered by the edges above.

```findings
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 103
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D8 skips the build, every record and every check when kpi/baseline/artefact.json is missing, but D5 and the acceptance need that first run (crate present, baseline absent) to record and upload all nine figures as kpi-measured for the take-in, so this story's own pull request produces nothing to take in; the guard must skip only on the missing crates/spindle-kpi/Cargo.toml and leave a missing baseline to spindle-kpi check, which prints not held (rules.rs:214-217)"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 114
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D11 makes every backfill read kpi/baseline/artefact.json from GITHUB_SHA (main) over the tag's own copy, but only the recovery of a tag red on kpi needs that, so a backfill of any earlier tag that has the kpi job holds its smaller sizes against main's newer baseline and fails improved-not-taken (rules.rs:287); the body must say when main's copy replaces the tag's and that the D8 guard tests the tag's own tree"
```
