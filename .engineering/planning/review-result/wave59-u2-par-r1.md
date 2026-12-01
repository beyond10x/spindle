---
format: aep.planning-md/3
id: review-result:wave59-u2-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 59 U2
relations:
- reviews: story:loaded-runner-writer-verdict-flake
revision: 1
---
needs-revision

Two warnings, both about the story not naming the base it is judged against. U1 and U2 do not collide on any file today, because U1 is already merged into `wave/59` and U2 branches from it.

- story:loaded-runner-writer-verdict-flake — `## Scope` ends "Would collide with: no product file. Another unit of the same wave that edits either test file shares it", but `CHANGELOG.md` is also in this story's scope (`:242`), and U1 (`story:trace-nouns-specified`, a cited scope entry, merged at 3f2f1d45) already edited it. The line should name `CHANGELOG.md` as shared with U1, and say that the order is settled because U2 starts from `wave/59`, where the `### Added` entry of U1 sits above the new `### Fixed` — .engineering/planning/story/loaded-runner-writer-verdict-flake.md:251, with `CHANGELOG.md:9-36` at 3f2f1d45.
- story:loaded-runner-writer-verdict-flake — the Guard "`git diff` against the base changes only the two test files and `CHANGELOG.md`" and "does not change … `Taskfile.yml:284-285` … `kpi/baseline/test.json` … any file under `crates/*/src`" never says which base. U1's merge into `wave/59` changed `Taskfile.yml`, `kpi/baseline/test.json` and `crates/spindle-kpi-api` and `spindle-observe-api` sources. Against `main` or a merge-base the guard fails on U1's files. It must name 3f2f1d45 (`wave/59`), as line 24 does for the line references — .engineering/planning/story/loaded-runner-writer-verdict-flake.md:209.

**What you read:**
- 1 story body (the draft file), plus `aep plan artifact show` of the stored draft and of `story:trace-nouns-specified`.
- `git diff --name-only 3f2f1d45^1 3f2f1d45`, the head of `CHANGELOG.md`, `Taskfile.yml:284-285` and `kpi/baseline/test.json`.
- The cited test code in `adversary_concurrent_reads.rs` and `postgres.rs`.
- Surfaces: cited 1, inferred 0, unplaced 0.
- Acceptance reads traced to a producer in the set: 0 (the U1 state it reads is already merged, so no `depends_on` edge is needed).
- U1 does not touch `crates/spindle-host/tests/spindle-host/postgres.rs` or `adversary_concurrent_reads.rs`.

**What you could not establish:**
- I did not see the unit list of wave 59 beyond U1, so I judged only this story against U1.
- Whether `Store::commit_all` on a bare `PostgresStore` before `Host::supplied` works, whether the "world → Writes" sibling is enough, and whether the acceptance is checkable are out of my lane (design and acceptance critics).

```findings
[
  {"file": ".engineering/planning/story/loaded-runner-writer-verdict-flake.md", "line": 251, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the Scope's 'Would collide with' line names only the two test files and omits CHANGELOG.md, which is in this story's scope (cited) and which U1 (story:trace-nouns-specified, merged into wave/59) already edited; it should name CHANGELOG.md as shared with U1 and say the order holds because U2 branches from wave/59"},
  {"file": ".engineering/planning/story/loaded-runner-writer-verdict-flake.md", "line": 209, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the Guard diffs 'against the base' without naming it; U1's merge into wave/59 changed Taskfile.yml, kpi/baseline/test.json and crates/*/src files, so against main or a merge-base the guard fails on U1's files; name 3f2f1d45 (wave/59) as the base (cited)"}
]
```
