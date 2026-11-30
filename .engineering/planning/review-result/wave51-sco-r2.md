---
format: aep.planning-md/3
id: review-result:wave51-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

p2 has no scope finding. The findings are stale line references in four of the KPI story bodies, which the brief asked me to check against the tree. The shift of +2 was applied to most references but not all.

story:kpi-test-figures — D9 still names the test lane's exact-count rows as `52-53`; at c9fd6c7ba they are `test.workspace.tests` and `test.workspace.skipped` on lines 54-55, so the reference should read `54-55` — kpi-test-figures.md:93, tree scripts/kpi-catalogue.adversary-test.sh:54-55
story:kpi-test-figures — D9's order sentence still gives the build story's line as `57`; `build.gate.test_build_ms` is line 59 (57 is `test.workspace.slowest_ms`) — kpi-test-figures.md:94-95, tree scripts/kpi-catalogue.adversary-test.sh:59
story:kpi-test-figures — the scope entry reads "edit line 59, 72-73 and 60-62"; the docs rows are 74-75 and the ci rows 62-64 — kpi-test-figures.md:136, tree scripts/kpi-catalogue.adversary-test.sh:62-64,74-75
story:kpi-build-figures — D7 says "Line 56 above it is the test lane's"; the test lane's sampled rows are 56-58 and the row directly above line 59 is 58 — kpi-build-figures.md:74, tree scripts/kpi-catalogue.adversary-test.sh:56-58
story:kpi-docs-figures — the scope entry gives the ci story's lines as `60-62`; they are 62-64 (D9 at :76 already says 62-64) — kpi-docs-figures.md:111, tree scripts/kpi-catalogue.adversary-test.sh:62-64
story:kpi-ci-job-figures — D9 says "edits lines 60-62" while the same paragraph and the acceptance say 62-64; line 88 is one the +2 edit missed (the count of six changed lines does not include it) — kpi-ci-job-figures.md:88, tree scripts/kpi-catalogue.adversary-test.sh:62-64

References that do match the tree:
- The count check is `[ "$n" -eq 37 ]` at line 91.
- The enum comparison is at lines 97-101 (`cmp` at 98) and the table compare is at line 104.
- The table runs 39-75, with test 54-58, build 59-61, ci 62-64, artefact 65-73 and docs 74-75.

**p2 against its parent (`story:view-filter-on-an-omitted-parameter`, store revision 1)**
- I extracted 4 promises and traced all 4 to p2:
  1. A filter on an omitted `Optional` parameter answers as ESS's interpreter does, or is refused naming the parameter and the reason, and is never `501`. This is covered by p2-outcome.md:1-7 and D1/D2.
  2. What ESS answers is recorded first, with its version. This is in p2-why.md:7-13 (`ess` 0.99.22, `b2953be3f4d`).
  3. Memory, SQLite and PostgreSQL answer the same, with a case for each that fails before the change. This is in p2-acceptance.md:9-15 and D7.
  4. "No path of a view read with an omitted optional parameter answers `501`." p2 scopes it to filters that name the omitted parameter (p2-acceptance.md:30-32). D3 (p2-decisions.md:16-17) records the `501` that stays, so I do not count it as a silent narrowing.
- The round-1 reach finding on the last acceptance bullet is fixed.
- Reach beyond the parent: the `status.rs` row and regenerated docs (D6) follow the repository rule at AGENTS.md:212-215. The `CHANGELOG.md` line (D4) is a standing rule, so I count neither as reach.
- Files p2 shares with the four wave 51 KPI stories:
  - `CHANGELOG.md`, one line each in `[Unreleased]`.
  - `kpi/baseline/test.json`, through the test count. p2 takes nothing, and `story:kpi-test-figures` takes the count after the merges (its D3).
  - No other file is shared. The KPI stories touch `crates/spindle-kpi`, the workflows, `Taskfile.yml`, `scripts/` and `ess/kpi`. p2 touches `view.rs`, `host.rs`, `answer.rs`, `status.rs`, the new fixture, the host and ingress tests, and the generated `website/` files.

**What I read:** the brief, `sco-r1.md`, the five p2 plan files and the p2 store body (`aep plan artifact show`). I also read the five changed KPI bodies (`<id>.md` against `<id>.r4.md`), `kpi-docs-figures.md` and `kpi-test-figures.md` in full, and the tree's `scripts/kpi-catalogue.adversary-test.sh:36-110`. I spot-checked the cited lines in `view.rs`, `host.rs`, `answer.rs`, `target.rs` and `status.rs`, ESS `views.rs` at `b2953be3f4d`, and `AGENTS.md` and `CHANGELOG.md` in the tree.

**What I could not establish:**
- The ESS line numbers in p2-why.md:9 and :11 are a few lines off at `b2953be3f4d`. The filter evaluation is at about 207-216 (cited as 205-215), and the cited 11-16 and 487-512 were not re-read. The claims themselves hold.
- `kpi-release-artefact-figures.md:130-131` still names the old lines `60-62` and `72-73`. That story is not in wave 51, so I list it for the caller and did not count it as a finding.
- Out of my lane: whether the fixture and the PostgreSQL case are checkable as written (acceptance), and whether the CHANGELOG and `test.json` ordering is safe (parallel safety).

```findings
- file: <local path>
  line: 93
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D9 names the test lane's exact-count rows as lines 52-53; at c9fd6c7ba they are lines 54-55 of scripts/kpi-catalogue.adversary-test.sh"
- file: <local path>
  line: 95
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D9 gives story:kpi-build-figures' row as line 57; build.gate.test_build_ms is line 59 (line 57 is test.workspace.slowest_ms)"
- file: <local path>
  line: 136
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the scope entry says the other lanes edit 'line 59, 72-73 and 60-62'; the docs rows are 74-75 and the ci rows are 62-64"
- file: <local path>
  line: 74
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D7 says 'Line 56 above it is the test lane's'; the test lane's sampled rows are 56-58 and the row directly above line 59 is 58"
- file: <local path>
  line: 111
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the scope entry gives story:kpi-ci-job-figures' lines as 60-62; they are 62-64, as D9 at line 76 of the same body says"
- file: <local path>
  line: 88
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D9 says this story edits lines 60-62 while the same paragraph (line 87) and the acceptance (line 106) say 62-64; the table rows are 62-64"
```
