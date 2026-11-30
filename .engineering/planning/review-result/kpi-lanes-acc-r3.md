---
format: aep.planning-md/3
id: review-result:kpi-lanes-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on the KPI lane stories
relations:
- reviews: story:kpi-runtime-figures
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-ci-job-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-release-artefact-figures
revision: 1
---
needs-revision (acceptance critic, round 3, at 49631a56b)

- story:kpi-release-artefact-figures — D5 gives the take-in command `task kpi:take MEASURED=<dir> COMMIT=<the run's merge commit>` with no `LANES`, and `kpi:take` defaults to `runtime,test,build`, so as written it does not create `kpi/baseline/artefact.json`; the body must say `LANES=artefact`, as D10 does — .engineering/planning/story/kpi-release-artefact-figures.md:88-89 against Taskfile.yml:516 and .engineering/planning/story/kpi-release-artefact-figures.md:115
- story:kpi-release-artefact-figures — the scratch-case command `spindle-kpi check --measured <downloaded kpi-measured> --commit <that run's merge commit>` omits `--job`, `--lane` and `--against`, which `check` requires, so it exits with a usage error and never prints `kpi: worse artefact.release.<target>.published_binary_bytes`; the body must give `--job release --lane artefact --against none` (or a tag) — .engineering/planning/story/kpi-release-artefact-figures.md:147-150 against crates/spindle-kpi/src/main.rs:39-52
- story:kpi-release-artefact-figures — D4 says the `kpi` job "measures the archives and UI bundles it downloads", but the figure is the size of the `b10x-spindle` inside the archive (Outcome :8-10) and the job downloads only `.tar.gz` files, so an implementation that runs `--bytes-of` on the archive passes every stated check while recording the wrong number; the body must say the job extracts `b10x-spindle` before `--bytes-of` — .engineering/planning/story/kpi-release-artefact-figures.md:77-79 against .github/workflows/release.yml:384-397 and :403-410
- story:kpi-release-artefact-figures — D8 says a backfill of a tag older than this story "holds nothing and passes", but no acceptance line observes it, and the `kpi` job builds `spindle-kpi` from the checked-out tag (`release.yml:53-58`, `ref: inputs.tag`), whose tree has no `crates/spindle-kpi` before 0.43.0; the acceptance must name a check that a pre-story backfill passes `kpi`, or the body must say where the `kpi` job gets its `spindle-kpi` — .engineering/planning/story/kpi-release-artefact-figures.md:99-100 against .github/workflows/release.yml:53-58

## Round-2 findings

- acc-r2 (release: `release-image` has no figures on a pull request): resolved. D4 puts the size in `image-size-<target>` with no event condition (release:24-26, :76-83), the acceptance has the pull request compare all nine (:142-146), and the cause is real at `release.yml:573-585`.
- des-r2 (release D5: first run fails `missing`; take reads files that exist only on the runner): resolved in the body. The first run passes "not held" (:84-90), `kpi` uploads `kpi-measured` on every event (:30, :87), and the implementor downloads it (:88). The take command it names is wrong; see finding 1.
- sco-r2 (release D3: `--against none`): resolved. `--against` is the previous release tag via `git describe` (:67-75), with an adversary case that refuses `--against none` and a checkout without tags (:135-136). Tag lines `release.yml:53-58` match.
- par-r2: approve, no findings.
- acc-r2 notes, outside the findings: "release D5 fails `missing`" is fixed (:85-86). "`kpi:take` reads local measurements" is fixed by the download (:88). The CI wall bands seeded without the new last step are still unaddressed (ci-job:50-62), which is not a defect of the acceptance.

Round 3 changes, judged:

- Release D10 is observable: the `pull_request` paths gain `Cargo.toml` and `kpi/baseline/artefact.json` (a red/green adversary case, :136-137), and AGENTS.md § Cutting a release names the take-in (:138). The rule lines `rules.rs:279` and `:287` match.
- The docs build bound of 180 s is stated (docs-figures:51-53) and the acceptance does not depend on it.
- Test D4 names the `RUNS` file a scratch helper (test-figures:64-67), and `Taskfile.yml:521-526` matches.
- No lane story other than release has a finding. The line references I spot-checked at 49631a56b all hold: the Taskfile ranges, `ci.yml:20-136`, `:232-298`, `:146`, `pages.yml:17-62`, `:41-47`, `:51-55`, `:19-25`, `Cargo.lock` at 336 packages and 14 duplicate names, and the runtime-figures source ranges.

Files shared with story:run-reads-cloudspec-events-environment (wave 50):

- `CHANGELOG.md`: all six lane stories, one line each.
- `kpi/baseline/test.json`: the wave 50 story adds tests, which move the exact `test.workspace.tests`. Whichever of it and the test, runtime and build stories lands later takes the count again (test D3, runtime D10, build D5).
- Any `Cargo.toml` that story edits would run the release workflow once release D10 lands.
- `Cargo.lock`: only if it adds a dependency.
- No lane story edits `crates/spindle-cli`. Runtime D4 only reads `processes.rs:370`.

What I read: 6 artifacts (the six files in `stories-r3`, none opened through the store), the brief, `acc-r2.md`, `des-r2.md`, `par-r2.md`, `sco-r2.md`, and at 49631a56b via `git show`: `release.yml`, `ci.yml`, `pages.yml`, `Taskfile.yml`, `within.sh`, `AGENTS.md`, `crates/spindle-kpi/src/{main,record,rules}.rs`, `ess/kpi/artefact.json` and `Cargo.lock`. I also read the wave 50 story with `aep plan artifact show`. The worktree HEAD is `7013ba669` (release/0.43.0, a descendant of 49631a56b).

What I could not establish:

- Whether the headline acceptance sentences in all six stories (up to three outcomes joined by "and", for example release :126) are one statement. Round 2 let the pattern pass and I have not raised it.
- Out of lane (design): D10 makes every pull request that touches a `Cargo.toml` run the release workflow, where a shrink fails `improved-not-taken` until the next release take-in. AGENTS.md also puts the take-in "between steps 2 and 3", before the pull request that runs the workflow exists (release:120 against AGENTS.md:249-252).
- Out of lane (design): runtime `figures_are_the_same_on_two_runs` (:84-85) counts allocations in one process twice, and first-use initialisation could make the second count differ. Only the implementation shows it.
- Out of lane (scope): the `kpi` job in `release.yml` and the check in the PostgreSQL job are not among the jobs CI already requires.

```findings
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 88
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D5 gives the take-in command `task kpi:take MEASURED=<dir> COMMIT=<the run's merge commit>` with no LANES, and kpi:take defaults to runtime,test,build (Taskfile.yml:516), so as written it does not create kpi/baseline/artefact.json; the body must say LANES=artefact, as D10 does at :115"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 147
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the scratch-case command `spindle-kpi check --measured <downloaded kpi-measured> --commit <that run's merge commit>` omits --job, --lane and --against, which check requires (crates/spindle-kpi/src/main.rs:39-52), so it exits with a usage error and never prints `kpi: worse artefact.release.<target>.published_binary_bytes`; the body must give --job release --lane artefact --against none (or a tag)"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 77
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D4 says the kpi job 'measures the archives and UI bundles it downloads', but the figure is the size of the b10x-spindle inside the archive (Outcome :8-10) and the job downloads only .tar.gz files (release.yml:403-410), so an implementation that runs --bytes-of on the archive passes every stated check while recording the wrong number; the body must say the job extracts b10x-spindle before --bytes-of"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 99
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D8 says a backfill of a tag older than this story 'holds nothing and passes', but no acceptance line observes it, and the kpi job builds spindle-kpi from the checked-out tag (release.yml:53-58, ref inputs.tag), whose tree has no crates/spindle-kpi before 0.43.0; the acceptance must name a check that a pre-story backfill passes kpi, or the body must say where the kpi job gets its spindle-kpi"
```
