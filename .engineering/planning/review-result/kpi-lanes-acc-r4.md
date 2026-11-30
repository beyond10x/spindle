---
format: aep.planning-md/3
id: review-result:kpi-lanes-acc-r4
kind: review-result
status: active
title: Plan critic (acceptance), round 4, on the KPI lane stories
relations:
- reviews: story:kpi-runtime-figures
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-ci-job-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-release-artefact-figures
revision: 1
---
needs-revision (acceptance critic, round 4, at 49631a56b)

- story:kpi-release-artefact-figures — D8's guard and D5 with the acceptance cannot both be observed on the story's own first run. D8 has the `kpi` job test for `crates/spindle-kpi/Cargo.toml` and for the baseline file, and when either is missing "skips the build of `spindle-kpi` and every record and check step, and passes". The scratch-case line and D5 say the first run on the pull request has no `kpi/baseline/artefact.json`, prints "not held" and "uploads `kpi-measured` with all nine figures". With the crate present and the baseline absent, D8 as written records nothing, so there is nothing to upload and `kpi:take` has nothing to take in. The adversary case demands exactly that guard order. The body must split the guard:
  - the crate missing means skip and pass;
  - the baseline missing with the crate present means build, record, print "not held", upload and pass.
  The cases must cover both. — .engineering/planning/story/kpi-release-artefact-figures.md:103-108 and :166-168 against :87-94, :179-181 and `crates/spindle-kpi/src/rules.rs:214-217` ("not held")

## Round-3 findings

Acceptance (acc-r3):

- acc-r3 release D5, no `LANES`: resolved. `task kpi:take LANES=artefact MEASURED=<dir> COMMIT=<sha>` is at kpi-release-artefact-figures.md:91-94, and `Taskfile.yml:516` is the default it overrides.
- acc-r3 scratch-case flags: resolved. `--job release --lane artefact --against <the previous release tag>` is at :184-186, and `crates/spindle-kpi/src/main.rs:42-58` holds `--job`, `--lane` and `--against` as required.
- acc-r3 D4 `--bytes-of` on the archive: resolved. D4 :79-81 extracts `b10x-spindle-<version>-<target>/b10x-spindle` and never measures the `.tar.gz`. The adversary case is at :165. The member name matches `release.yml:398`.
- acc-r3 D8 backfill of an older tag: resolved for the missing crate. D8 :103-108 and the acceptance case :169-171 say where `spindle-kpi` comes from and what a pre-story tag prints. D8's baseline-missing branch is the new finding above.

Design (des-r3):

- test D4/D8, build D3, ci-job D2 and docs D1/D2 (seed against the adversary table): resolved. Each story edits its own table lines with the seed (test D9 :206-214, build D7 :70-76, ci-job D9 :84-90, docs D9 :189-194). Each has an acceptance line (test :229-232, build :88-89, ci-job :106-107, docs :215-217) and lists the script with its line range in Scope. The ranges match the table at `scripts/kpi-catalogue.adversary-test.sh:39-73`, and the compare is at :102. The `depends_on` edges in the store give test, then build and docs, then ci-job. Runtime seeds no band and says so (D11 :80-81).
- release D8 (a backfill has no crate): see finding 1.
- release D10 (`SOURCE_DATE_EPOCH` cited wrongly): resolved. D10 :139-145 names the same tree, `--locked` (`release.yml:318`) and the pinned toolchain, says the build step sets none (`:306-330`), and makes the first tag run the proof.

Parallel safety (par-r3, findings 1 to 5):

- Findings 1 to 4 (test, build, ci-job and docs, the table): resolved as above.
- Finding 5 (release D9 B): resolved. Lines 63-71 and `p1` to `0` are at kpi-release-artefact-figures.md:121-123 and in Scope :203.

Scope (sco-r3): approve with no findings.

Round 4 changes, judged:

- Every "a figure id beyond these" fallback names the table, `[ "$n" -eq 35 ]` (line 89) and the enum comparison (lines 95-99). Runtime D11 :74-81, test D8 :199-205, build D6 :62-69, ci-job D8 :77-83, docs D8 :182-188 and release D9 :124-128 all do. The tree holds these at the cited lines. The lane counts add up to 35 (13, 5, 3, 3, 9, 2).
- docs D10 is observable. The `pages_departures` regex at `scripts/gate-scripts.adversary-test.sh:695` needs the exact `sh scripts/within.sh <n> cargo run --locked -p spindle-docs -- generate --check` line, and `WITHIN_RECORD` in `env:` leaves it alone. Acceptance :215-217 requires that case to pass.
- release D4, the D5 take-in command and the scratch-case flags are observable and match the tree.
- release D10 and D11 are observable: the adversary cases at :164-168 and the AGENTS.md acceptance at :172-175. AGENTS.md step 3 is at `AGENTS.md:251-254` and § Cutting a release at :237-262.
- The docs and test catalogue-adversary messages match: `FAIL: table: ess/kpi/<lane>.json is not the table's lane <lane>:`.

## Files shared with story:run-reads-cloudspec-events-environment (wave 50)

- `CHANGELOG.md`: all six lane stories add one line each.
- `kpi/baseline/test.json`: the wave 50 story adds tests, which move the exact `test.workspace.tests`. The later of it and the test, runtime and build stories takes the count again (test D3, runtime D10, build D5).
- `Cargo.toml` and `Cargo.lock`: only if the wave 50 story changes a dependency. A `Cargo.toml` edit then runs the release workflow once release D10 lands.
- `kpi/baseline/artefact.json`: the wave 50 story changes `spindle-cli`, so `published_binary_bytes` moves. The release pull request takes it in (D10).
- No lane story edits `crates/spindle-cli`. Runtime D4 only reads `processes.rs:370`.

What I read: 6 artifacts (the six files in `stories-r4`, whole; not opened through the store, which holds the round-2 text), the brief, `acc-r3.md`, `des-r3.md`, `par-r3.md` and `sco-r3.md`. At 49631a56b I read the following with `git show`:
- `release.yml` (:8-20, :40-60, :304-332, :380-412, :488-496, :570-600)
- `AGENTS.md` :235-265
- `crates/spindle-kpi/src/main.rs` :30-70
- `Taskfile.yml` :60-70 and :485-526
- `scripts/kpi-catalogue.adversary-test.sh` :1-140
- `scripts/gate-scripts.adversary-test.sh` :670-720
- `pages.yml` :15-65

I also read the store's `graph` for the `depends_on` edges.

What I could not establish:

- Whether the headline sentences join independent outcomes with "and" (release :154 has three). Round 2 and round 3 let the pattern pass and I have not raised it.
- Out of lane (design): D5's wording and the `kpi:take` staleness rule ("on CI of another run") on a take-in made from the release pull request's run. I did not check how `take` reads the run.
- Out of lane (design): whether D11's `git show "$GITHUB_SHA:kpi/baseline/artefact.json"` places the file where `spindle-kpi check` reads its baseline. The body says "over the tag's copy" without naming the write.
- Out of lane (parallel safety): the adjacent table hunks (lines 54-56 and 57; 60-62 and 72-73) rely on the `depends_on` order alone.

```findings
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 103
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D8 has the kpi job skip the build of spindle-kpi and every record and check step when either crates/spindle-kpi/Cargo.toml or the baseline file is missing, and the adversary case :166-168 demands that guard; D5 and the acceptance :179-181 need the story's own first pull-request run, with the crate present and kpi/baseline/artefact.json absent, to print 'not held' and upload kpi-measured with all nine figures, which the skip makes impossible so the take-in has nothing to take; the body must skip only on the missing crate and let a missing baseline build, record, print 'not held' and upload, with a case for each"
```
