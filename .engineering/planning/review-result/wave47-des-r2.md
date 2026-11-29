---
format: aep.planning-md/3
id: review-result:wave47-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision

story:kpi-release-artefact-figures — D5 has the first run fail `missing` and takes the values with `task kpi:take` from that run, but story:kpi-ratchet-check passes a lane with no baseline file as "not held", and the `kpi` job uploads no `target/kpi/measured/`, so the take (and the acceptance check "on the downloaded measurements") reads files that exist only on the runner; the body must say the first run passes "not held" and the `kpi` job uploads its measurements as an artifact that `kpi:take` reads — .engineering/planning/story/kpi-release-artefact-figures.md:86-89, .engineering/planning/story/kpi-release-artefact-figures.md:43-48, .engineering/planning/story/kpi-release-artefact-figures.md:124-126, .engineering/planning/story/kpi-ratchet-check.md:44-46

## Round-1 findings

- 1 (no measurement writer, blocker): resolved. `spindle-kpi record` with `--from-file` and `--bytes-of`, and `spindle_kpi::record` for tests, are the one writer (.engineering/planning/story/kpi-ratchet-check.md:29-39); the lanes call it (test-figures:50-53, docs-figures:42-44, release:43-46, runtime:50-52, ci-job:46-47); `WITHIN_RECORD` writes one integer that `record --from-file` turns into a measurement (test-figures:76-79).
- 2 (docs check step fails `missing` on `ci.docs.wall_ms`, blocker): resolved. `check` takes a lane list (ratchet-check:40-43, D8 :127-129); the docs step names `--lane docs` (docs-figures:30-31, D6 :80-82); ci-job-figures names both steps (:48-51).
- 3 (gate-binary size writer chosen by landing order, warning): resolved by withdrawal; the story is archived (kpi-gate-binary-figure.md:5,84-105), its edge from ci-job-figures is gone (aep plan artifact graph), and `--bytes-of` is the one size writer.
- 4 (release build in the Gate unbounded, blocker): resolved by withdrawal; the Gate builds no release binary (epic:46-48, D4 :74-77).

## What I read

12 artifacts (epic, 10 draft stories, the archived kpi-gate-binary-figure) with `aep plan artifact show` and the files at 6778c5565, `git diff --stat fca2e6444 6778c5565`; `aep plan artifact relations`, `graph`, `validate` (valid; only stale review-result lines of other artifacts) and `waves` (catalogue wave 8, ratchet-check 9, release and runtime 10, test 11, build and docs 12, ci-job 13); `website/ux/core/ratchet.ts:60-105`, `.github/workflows/release.yml:1-30` and its checkout and upload lines, `Cargo.toml:1-12`. Edges walked: 41 (18 depends_on, 11 decomposes, 12 serves), out of the set to `vision:spindle`; no cycle. Longest depends_on chain is 5 (catalogue or macos, ratchet-check, test, build or docs, ci-job); not a queue: macos-lanes-within-budget, docs-page-check-cached and catalogue start together, release and runtime run beside test after ratchet-check. The ratchet-check edge to macos-lanes-within-budget records a shared `ci.yml` and `Taskfile.yml` (ratchet-check:190-192), so it is an ordering for a shared file, not a serialising chain. Acceptance reads traced to a producer in the set: 21; recorded by an edge (direct, or through ratchet-check to catalogue): 21. No split abstraction: the catalogue story owns every enum and catalogue entry, ratchet-check owns record, check, take and seed, each lane owns only its baseline file and its bands.

## What I could not establish

- Out of lane (scope): the owner constraint "checks run inside jobs CI already requires" against the new `kpi` job of the release workflow (release:43-48) and the check in the PostgreSQL job, which is not required (test-figures D5 :93-96); epic D4 accepts the first, nothing in the epic names the second.
- Out of lane (scope): epic D2 still says exact figures have tolerance 0 (epic:69) while the catalogue sets `percent: 1` on the nine artefact figures (catalogue:112-114, release D1).
- Out of lane (parallel safety): runtime-figures and test-figures both edit `kpi/baseline/test.json` and have no edge between them (runtime D10 :100-102); `aep plan artifact waves` orders them in waves 10 and 11 anyway.
- Out of lane (acceptance): the `stale` rule (ratchet-check:57-58) against a local `check` on measurements a pull-request run recorded at its merge commit (release.yml:58 checks out `github.sha`), as release:124-126 does.

```findings
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 86
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D5 has the first run fail `missing` and takes the values with `task kpi:take` from that run, but story:kpi-ratchet-check passes a lane with no baseline file as \"not held\", and the `kpi` job uploads no `target/kpi/measured/`, so the take (and the acceptance check \"on the downloaded measurements\") reads files that exist only on the runner; the body must say the first run passes \"not held\" and the `kpi` job uploads its measurements as an artifact that `kpi:take` reads"
```
