---
format: aep.planning-md/3
id: review-result:kpi-lanes-des-r3
kind: review-result
status: active
title: Plan critic (design), round 3, on the KPI lane stories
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

kpi-test-figures — D4 has `task kpi:seed` rewrite the bands in `ess/kpi/test.json`, but `check:kpi-catalogue-adversary` (part of `task check`) pins every catalogue tolerance to an embedded table, and the body does not say the table moves with the band: `test.workspace.slowest_ms` is `empty` there and `kpi:seed` writes a `percent`, so the Gate goes red in this story's own pull request unless the story updates its lane's table lines in `scripts/kpi-catalogue.adversary-test.sh` or the table stops pinning sampled bands — .engineering/planning/story/kpi-test-figures.md:17-19, :58-67, :111-129 against scripts/kpi-catalogue.adversary-test.sh:38-75, :76-86, :102 and Taskfile.yml:31 at 49631a56b

kpi-build-figures — D3 seeds `build.gate.test_build_ms` into `ess/kpi/build.json`, which `check:kpi-catalogue-adversary` compares with the table line `build build.gate.test_build_ms gate ms lower sampled p45`, and no scope line names `scripts/kpi-catalogue.adversary-test.sh`; the body must either carry that table line with the seeded band or name the one change that stops the table pinning sampled bands — .engineering/planning/story/kpi-build-figures.md:53-56, :62-67, :90-105 against scripts/kpi-catalogue.adversary-test.sh:38-75 and :102

kpi-ci-job-figures — D2 seeds all three `ci.*.wall_ms` bands, and the adversary table pins them as `p20`, `empty` and `p37`, so the Gate fails on the seeded values; `ci.macos.wall_ms` goes from `{}` to a `percent` for certain. The body must say who changes those table lines — .engineering/planning/story/kpi-ci-job-figures.md:14-17, :50-62, :104-114 against scripts/kpi-catalogue.adversary-test.sh:38-75, :76-86 and :102

kpi-docs-figures — D1 and D2 seed `docs.page_check_ms` and `docs.build_ms`, both `empty` in the adversary table, so `kpi:seed` writing a `percent` makes `check:kpi-catalogue-adversary` fail in this story's Gate, and the Scope names only `scripts/gate-scripts.adversary-test.sh` — .engineering/planning/story/kpi-docs-figures.md:39-47, :88-100 against scripts/kpi-catalogue.adversary-test.sh:38-75, :76-86 and :102

kpi-release-artefact-figures — D8 says a backfill of a tag older than this story "holds nothing and passes", but D4 makes the `kpi` job the only one that builds `spindle-kpi` and a backfill checks out the old tag's tree (`ref: ${{ needs.provenance.outputs.commit }}`, which is `inputs.tag`'s commit), which has no `crates/spindle-kpi` to build, so `kpi` fails and `sign` and `publish` need its success. The body must say the job detects the missing crate or baseline, prints a line and passes without building, and the adversary cases must cover it (or the job builds `spindle-kpi` from `main`) — .engineering/planning/story/kpi-release-artefact-figures.md:76-79, :99-100 against .github/workflows/release.yml:58 and :226

kpi-release-artefact-figures — D10 grounds "the tag run then measures the same bytes" on "the binaries are built with `SOURCE_DATE_EPOCH` from the commit (`release.yml:446`, `:544`)", but `:446` is the `sbom` step and `:544` the image build; the `build` step that makes the binary (`:306-330`, `cargo auditable zigbuild --locked --release`) sets none. The sentence must cite the real ground (same tree, locked dependencies, pinned toolchain) or say the first tag run is the proof and names the figure it checks — .engineering/planning/story/kpi-release-artefact-figures.md:116-119 against .github/workflows/release.yml:446, :544 and :306-330

## Round-2 findings

- design, release D5 (first run `missing`, `kpi:take` reading files that exist only on the runner): resolved. D5 has the first run pass "not held", matching `crates/spindle-kpi/src/rules.rs:214-217` and kpi-ratchet-check "printed as not held". The `kpi` job uploads `kpi-measured` on every event and the take downloads it with `gh run download` (kpi-release-artefact-figures.md:30, :84-90, acceptance :142-146).
- acceptance, image figures on a pull request (`release-image` `missing`): resolved. The `image` job writes `image-size-<target>` with no event condition and the `kpi` job records it with `--from-file` (:24-25, D4 :79-83, adversary case :134-135). The existing ID record and upload stay off pull requests (`release.yml:573-585`).
- scope, D3 `--against none` (nothing held the baseline-worse rule for the artefact lane): resolved. D3 compares against the previous release tag and fetches tags (:67-75). The tree supports it: `rules.rs:223-228` prints "no baseline on <rev>; not compared" for a tag without the file, and `:155-163` resolves the revision. D3 sets `fetch-depth: 0` and `fetch-tags: true` as provenance does (`release.yml:53-58`).
- Round 3 changes: the D10 line references check out (`rules.rs:279`, `:287`; `release.yml:13-17`, `:492`, `:573-585`, `:592-595`, `:703-704`, `:807-808`, `:931-932`, `AGENTS.md:237`), except the two in the finding above. The docs bound of 180 s (docs D3 :51-53) fits under `timeout-minutes: 15` (`pages.yml:20`) with the 660 s page check. Test D4 (:64-67) names the seed runs file as a scratch helper, which the no-Python rule allows.

## Files shared with story:run-reads-cloudspec-events-environment (wave 50)

- `CHANGELOG.md`: all six lane stories, one line each.
- `kpi/baseline/test.json`: the run-reads story adds tests, so once `story:kpi-test-figures` has landed, the exact `test.workspace.tests` is `improved-not-taken` until the later pull request takes the count. This is already the rule of runtime D10 and build D5.
- `Cargo.lock`: shared only if run-reads adds a dependency. Then `build.lock.packages` and `build.lock.duplicates` move, and `story:kpi-build-figures` (the figures), `story:kpi-runtime-figures` and `story:kpi-test-figures` (the lock's dev-dependency entries) are the ones touched.
- No lane story edits `crates/spindle-cli` run or egress code. `story:kpi-runtime-figures` only reads `crates/spindle-cli/tests/spindle-cli/processes.rs:370`.

## What I read

All six round-3 story files whole. Store: `aep plan artifact show` for `story:kpi-ratchet-check`, `story:kpi-catalogue-specified`, `story:run-reads-cloudspec-events-environment` and `epic:kpi-ratchet`; `aep plan artifact relations`, `graph`, `validate` (valid) and `waves --status draft`. The four round-2 verdicts. Tree at 49631a56b (read with `git show`): `release.yml`, `ci.yml`, `pages.yml`, `Taskfile.yml`, `AGENTS.md` § Cutting a release, `scripts/release-linux-binary.adversary-test.sh`, `scripts/kpi-catalogue.adversary-test.sh`, `crates/spindle-kpi/src/{rules,baseline,record,main}.rs`, `ess/kpi/*.json` and `crates/spindle-cli/build.rs`.

Edges walked: about 30 among and around the set (15 `depends_on` between the six, 2 from ratchet-check, 6 `decomposes`, 6 `serves`), including out to the catalogue, macOS and docs-page stories and `vision:spindle`. No cycle. The longest chain is ratchet-check, then test, then build, then ci-job: not a queue, since runtime and release hang off ratchet-check alone.

I traced about 20 acceptance reads of state another story in the set produces. 20 of the 20 are recorded by an edge, directly or through ratchet-check, test or build. The exceptions are the conditional `kpi/baseline/test.json` count shared by runtime and build, and the `Cargo.lock` entries, which have no edge by design (runtime D10, named on both sides). The cut is by lane, each lane end to end, so no horizontal slice. No split abstraction: `WITHIN_RECORD` and `measure` come from test-figures, and build and docs depend on it.

## What I could not establish

- Out of lane (parallel safety): the adversary-table finding also makes four lane stories edit one script, `scripts/kpi-catalogue.adversary-test.sh`, on separate lines of one heredoc. The choice between "each story edits its lane's lines" and "one change stops pinning sampled bands" is the drafter's. The fallback "a figure id beyond these" in every lane story would also break that script's `[ "$n" -eq 35 ]` and its enum comparison.
- Out of lane (parallel safety): `aep plan artifact waves` lists `story:console-image-published` colliding with `story:kpi-release-artefact-figures` on `release.yml`, `story:console-server` with test and build on `Taskfile.yml`, and `story:control-runs-its-own-specification` with four lane catalogues. None is in wave 50.
- Out of lane (acceptance and scope): D10 puts the artefact take-in in the release pull request, but `release.yml`'s pull-request run is not a required check and AGENTS.md step 3 merges "once CI's Gate is green". A skipped take-in fails `kpi` on the tag run, after the tag is immutable, and no body says what the release then does.
- Out of lane (scope): the D10 trigger also runs the full release matrix on any pull request that changes root `Cargo.toml`, where the exact figures fail on drift that pull request did not cause (a shrink at any distance, growth over 1 %); the body prices the run, not the red. Whether the paths entry is `Cargo.toml` or `**/Cargo.toml` is not stated.
- Out of lane (acceptance): when `kpi:seed` computes a band wider than the catalogue's starting band, it refuses without `AUTHORIZED_BY` (`crates/spindle-kpi/src/baseline.rs:258-267`). The lane bodies do not say what to do then.

```findings
- file: .engineering/planning/story/kpi-test-figures.md
  line: 58
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D4 has task kpi:seed rewrite the bands in ess/kpi/test.json, but check:kpi-catalogue-adversary (in task check, Taskfile.yml:31) pins every catalogue tolerance to an embedded table (scripts/kpi-catalogue.adversary-test.sh:38-75, cmp at :102) and the body does not say the table moves with the band: test.workspace.slowest_ms is empty there and kpi:seed writes a percent, so the Gate fails in this story's own pull request; the story must update its lane's table lines or the table must stop pinning sampled bands"
- file: .engineering/planning/story/kpi-build-figures.md
  line: 53
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D3 seeds build.gate.test_build_ms into ess/kpi/build.json, which check:kpi-catalogue-adversary compares with the table line p45 (scripts/kpi-catalogue.adversary-test.sh:38-75, :102), and no scope line names that script; the body must carry the table line with the seeded band or name the one change that stops the table pinning sampled bands"
- file: .engineering/planning/story/kpi-ci-job-figures.md
  line: 50
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D2 seeds the three ci.*.wall_ms bands, which the adversary table pins as p20, empty and p37 (scripts/kpi-catalogue.adversary-test.sh:38-75, :102), so the Gate fails on the seeded values and ci.macos.wall_ms goes from {} to a percent for certain; the body must say who changes those table lines"
- file: .engineering/planning/story/kpi-docs-figures.md
  line: 39
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D1 and D2 seed docs.page_check_ms and docs.build_ms, both empty in the adversary table (scripts/kpi-catalogue.adversary-test.sh:38-75, :102), so kpi:seed writing a percent makes check:kpi-catalogue-adversary fail in this story's Gate, and the Scope names only scripts/gate-scripts.adversary-test.sh"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 99
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D8 says a backfill of a tag older than this story holds nothing and passes, but D4 makes the kpi job the only builder of spindle-kpi and a backfill checks out the old tag's tree (release.yml:58, :226), which has no crates/spindle-kpi, so kpi fails and sign and publish need its success; the body must say the job detects the missing crate or baseline, prints a line and passes without building, with an adversary case, or builds spindle-kpi from main"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 116
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D10 grounds the tag run measuring the same bytes on the binaries being built with SOURCE_DATE_EPOCH (release.yml:446, :544), but those lines are the sbom step and the image build and the binary build step (:306-330) sets none; the sentence must cite the real ground or name the first tag run as the proof"
```
