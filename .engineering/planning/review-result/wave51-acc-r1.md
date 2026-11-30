---
format: aep.planning-md/3
id: review-result:wave51-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
revision: 1
---
needs-revision

p1-acceptance.md:
- story:commands-as-fast-as-0-25 — the "Fixed" bullet sets a 5 % CPU and 5 % wall bound, but the plan's own probe spreads wider, so two runs can give two answers; it also never says whether "within 5 % ... alternated four times" means every pair or the median — <local path> (spread: p1-why.md:16-19 shows CPU ticks 22 to 26 and wall 319 to 440 ms, "±20 %", while p1-why.md:21-22 says a wall time cannot hold a 30 % band)
- story:commands-as-fast-as-0-25 — the "Held" bullet names "the exact figure of D5" but D5 lists three candidates (allocations, store calls, log calls) and none is chosen; it has no branch for a cause that no in-process count moves, such as pure CPU, so it can never be judged met or waived — p1-acceptance.md:13-14 (p1-decisions.md:32-37; the unconditional outcome sentence is at p1-outcome.md:5-6)
- story:commands-as-fast-as-0-25 — the "Reproduced" stop branch ("the story stops here and reports that, with the shapes tried") names no closing state, no minimum set of shapes (the D2 guess plus the consumer's answer to Q1), and does not say that the Bisected, Fixed, Held and CHANGELOG bullets fall away; read literally they stay unmet — p1-acceptance.md:6-7 (and :8-16)

p2-acceptance.md:
- story:view-filter-on-an-omitted-parameter — the quoted form `any: [not defined(param.session_id), …]` does not match what the writer prints, so a test built on it cannot pass. D2 says the detail is "written by the same `flow` writer as `guard`", and that writer prints `{all: [defined(note), …]}` and `{not: defined(param.tag)}`, so the guarded form comes out as `{any: [{not: defined(param.session_id)}, …]}`. The acceptance and D2 must give the literal the writer prints — p2-acceptance.md:7-8 (p2-decisions.md:11; crates/spindle-cli/tests/spindle-cli/view_field_filters.rs:452; crates/spindle-host/tests/fixtures/adversary-w26-u2/domains/bench.yaml:180)
- story:view-filter-on-an-omitted-parameter — the last bullet claims "No path of a view read with an omitted `Optional` parameter answers `501`" over "every view of the fixture", but names no fixture. A view whose filter is unknown for another reason (a row's `Optional` field, D3) still answers 501 with a parameter omitted, so this bullet contradicts the bullet at lines 16-17 unless it is limited to filters that name the omitted parameter — p2-acceptance.md:22-23 (p2-acceptance.md:16-17; p2-decisions.md:13)
- story:view-filter-on-an-omitted-parameter — D5's second case (a row decided without the missing parameter, `any: [y == 1, x == param.x]` on `y == 1`, answers rows) has no acceptance bullet; only the empty-source case is checked, so a rule "refuse when any row exists" passes — p2-acceptance.md:15 (p2-decisions.md:18-20)
- story:view-filter-on-an-omitted-parameter — the PostgreSQL cases are "ignored without `SPINDLE_TEST_DATABASE_URL`" and run in `task check:postgres`, not in the test step. The bullet names neither that task nor the need that the PostgreSQL cases ran, so a closer can pass the story with them ignored — p2-acceptance.md:1-3 and :5 (crates/spindle-host/tests/spindle-host/postgres.rs:8, Taskfile.yml:201-207)

What I read: 2 artifacts (p1 and p2, 10 plan files: outcome, why, decisions, acceptance, scope each, via `cat -n` on the scratch files). I did not run `aep plan artifact show`. I checked the tree with `git show` and `git grep`: view.rs, `check:kpi`, `list_with`, the postgres tests and lane, conformance.toml, the guard writer's output tests and the 0.25.0 tag.

What I could not establish:
- The conformance bullet ("same pass, skip and fail counts") names no command. conformance.toml holds `skipped = 0` and `known_failed = 0`, so it is probably checkable, but I did not run it.
- I did not confirm the exact text `kpi: worse runtime.…` that `task check:kpi` prints. The format is plausible from `rules.rs:53`.
- The tree's HEAD is c9fd6c7ba, not the 15eb37494 the plan files cite; I did not reconcile the two.
- Out of my lane (design, scope, parallel safety), not weighed in the verdict:
  - p1's fix files are unknown until the bisect (p1-scope.md:7-8).
  - p1 shares `kpi/baseline/*` and the catalogue table with story:kpi-test-figures and story:kpi-build-figures (p1-scope.md:14-15).
  - p2 shares no file with the four wave 51 kpi stories as far as I read.
  - D4's assumption that 18 release binaries are downloadable was not checked.

```findings
- file: <local path>
  line: 10
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the Fixed bullet sets 5 % CPU and 5 % wall bounds below the plan's own measured spread (p1-why.md:16-19, ticks 22 to 26, wall 319 to 440 ms) and does not say whether 'alternated four times' means every pair or the median, so two runs can give two answers"
- file: <local path>
  line: 13
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the Held bullet names 'the exact figure of D5' but D5 (p1-decisions.md:32-37) offers three candidates and picks none, and the bullet has no branch for a cause that no in-process count moves, so it cannot be judged met or waived"
- file: <local path>
  line: 6
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the Reproduced stop branch ('the story stops here and reports that, with the shapes tried') names no closing state, no minimum set of shapes, and does not say that the Bisected, Fixed, Held and CHANGELOG bullets fall away"
- file: <local path>
  line: 7
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the quoted form `any: [not defined(param.session_id), …]` is not what the flow writer prints (`{any: [{not: defined(param.session_id)}, …]}`, see view_field_filters.rs:452 and bench.yaml:180), so a test of the detail built on this literal cannot pass; the acceptance and D2 must give the literal the writer prints"
- file: <local path>
  line: 22
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the last bullet claims no 501 for 'every view of the fixture' with an Optional parameter left out, names no fixture, and contradicts the bullet at lines 16-17 (D3) for a view whose filter is unknown for another reason, unless it is limited to filters that name the omitted parameter"
- file: <local path>
  line: 15
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D5's second case (a row decided without the missing parameter still answers rows, p2-decisions.md:18-20) has no bullet; only the empty-source case is checked, so a rule that refuses whenever any row exists passes"
- file: <local path>
  line: 5
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the PostgreSQL cases are ignored without SPINDLE_TEST_DATABASE_URL and run in task check:postgres (postgres.rs:8, Taskfile.yml:201-207), but the bullet names neither that task nor the need that the cases ran, so the story can close with them ignored"
```
