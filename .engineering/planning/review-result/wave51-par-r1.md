---
format: aep.planning-md/3
id: review-result:wave51-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
revision: 1
---
needs-revision

- story:commands-as-fast-as-0-25 — its fix has no surface, yet the story sits in the same wave as story:view-filter-on-an-omitted-parameter. The fixture the story builds reads a view with an `Optional` filter parameter, and that read runs through `view.rs` `holds` and `host.rs` `held`, which the view-filter story edits. Remedy A: an ordering edge from the fix to the view-filter story, recording that file as the reason. Remedy B: split the story into measure-and-bisect (new files only) and fix, and keep the fix out of any concurrent set. (inferred; the plan admits the surface is unknown) — <local path> p1-decisions.md:11, p2-scope.md:17-18
- story:commands-as-fast-as-0-25 — it lands on `scripts/kpi-catalogue.adversary-test.sh` (the table and the `-eq 37` count at line 91 of the tree), which all four kpi stories also edit. It names only story:kpi-test-figures and story:kpi-build-figures, and cites `kpi/baseline/*`, which it does not write (it writes `runtime.json` only). It omits story:kpi-docs-figures (table lines 72-73) and story:kpi-ci-job-figures (lines 60-62), and states the overlap as "when they are in the same wave", which they are. Name the table as the shared surface and name all four. (cited) — p1-scope.md:9-15, p1-decisions.md:36-37; the kpi-docs-figures and kpi-ci-job-figures bodies (D9, `aep plan artifact show`)
- story:commands-as-fast-as-0-25 — its D5 test and any other test it adds change `test.workspace.tests`. story:kpi-test-figures creates that exact figure in `kpi/baseline/test.json` (not there yet) with tolerance 0, and says "two branches that each add tests conflict on that line". The body names neither the file nor the collision with story:view-filter-on-an-omitted-parameter, which adds tests too. Remedy A: an ordering edge to story:kpi-test-figures and between the two p-stories, recording the shared baseline line. Remedy B: split the surface so that only one of them adds tests. (cited, kpi-test-figures body) — p1-acceptance.md:1-2, p1-decisions.md:32-37; story:kpi-test-figures D3 (`aep plan artifact show`)
- story:view-filter-on-an-omitted-parameter — it adds tests on three stores, which changes the same exact `test.workspace.tests` line in `kpi/baseline/test.json` that story:commands-as-fast-as-0-25 and story:kpi-test-figures write. Its scope names neither the file nor the pair, and its "Would collide with: none" is wrong for this line. Name them, with an edge or a split. (cited) — p2-acceptance.md:1-4, p2-scope.md:14-18
- story:view-filter-on-an-omitted-parameter — `CHANGELOG.md` is shared with story:commands-as-fast-as-0-25 and the four kpi stories (each adds a line under `[Unreleased]`). p2's "Would collide with: none" omits it. State that it is a shared one-line entry, as the kpi bodies do. (cited, kpi bodies; inferred for p1 and p2) — p2-scope.md:16-18, p1-scope.md:13

What I read: 10 plan files, plus 6 store bodies (the 2 drafts and the 4 kpi stories) through `aep plan artifact show`. I also ran `aep plan artifact graph` and `relations`, and read the tree at `wave/50` for `scripts/kpi-catalogue.adversary-test.sh`, `host.rs` `held`, `answer.rs`, the `CHANGELOG.md` head, and `crates/spindle-host/tests/spindle-host/main.rs`.

Surfaces and reads:
- Of the 2 items, 1 is placed with **cited** surfaces (p2) and 1 with **inferred** surfaces (p1: fixture, script and held-figure files). 0 items are wholly unplaceable. One sub-surface is unplaced: p1's fix, per the first finding.
- I traced 3 acceptance reads to a producer: p1's `check:kpi` runtime lane read from story:kpi-runtime-figures, and p1's and p2's test-count read from the file story:kpi-test-figures creates. 0 are recorded by a `depends_on` edge. p1 has only `informed_by` to story:kpi-runtime-figures, which is already merged in the tree (5eba9f73c) though still `active` in the store, so that read is not blocking.

What I could not establish:
- p1's `release notes of each release` line (p1-decisions.md:38-39) names no file. `release.yml` is a candidate, and none of the four kpi stories touch it, so I found no collision.
- p2's "the fixture" in the last acceptance bullet (p2-acceptance.md:22) has no antecedent. If it means p1's `served-mix`, that is a reader beside its producer with no edge. The body should name the fixture.
- p2's new test module may need a `mod` line in `crates/spindle-host/tests/spindle-host/main.rs`, which p1's D5 test might also edit. Both are inferred, so I raised no finding.
- Out of my lane: the sibling bodies cite the count check as line 89 and `-eq 35`, but the tree has line 91 and 37. p1's scope has "89" and "37". The status page is generated from `crates/spindle-docs/src/status.rs`, so a regenerated page may belong in p2's scope. Both belong to the scope and acceptance critics.

```findings
- file: <local path>
  line: 7
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "story:commands-as-fast-as-0-25 has no surface for its fix, yet sits in one wave with story:view-filter-on-an-omitted-parameter, whose view.rs holds and host.rs held are on the path of the fixture's Optional-filter view read; the surface is inferred. Record an ordering edge with that file as the reason, or split measure-and-bisect from the fix and keep the fix out of any concurrent set"
- file: <local path>
  line: 14
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "scripts/kpi-catalogue.adversary-test.sh (table and count line) is shared with all four kpi stories, but the body names only kpi-test-figures and kpi-build-figures, cites kpi/baseline/* (not written by this story) as the shared surface, omits kpi-docs-figures (lines 72-73) and kpi-ci-job-figures (lines 60-62), and makes the collision conditional on 'the same wave'; name the table and all four, with an edge or a split"
- file: <local path>
  line: 1
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "tests this story adds change the exact test.workspace.tests line in kpi/baseline/test.json that story:kpi-test-figures creates (tolerance 0; two branches that each add tests conflict on that line), and story:view-filter-on-an-omitted-parameter adds tests too; the body names neither the file nor the pair; name them with an ordering edge or a split"
- file: <local path>
  line: 17
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the three-store tests this story adds change the exact test.workspace.tests line in kpi/baseline/test.json shared with story:commands-as-fast-as-0-25 and story:kpi-test-figures, so 'Would collide with: none' is wrong for that line; name the file and the pair with an ordering edge or a split"
- file: <local path>
  line: 16
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "CHANGELOG.md is shared with story:commands-as-fast-as-0-25 and the four kpi stories (a line each under Unreleased); the surface is inferred for the two p-stories and cited in the kpi bodies; state it as a shared one-line entry as the kpi bodies do"
```
