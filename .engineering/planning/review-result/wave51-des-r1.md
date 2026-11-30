---
format: aep.planning-md/3
id: review-result:wave51-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
revision: 1
---
needs-revision

Findings, one line each (`artifact — reason — citation`):

1. story:commands-as-fast-as-0-25 — two things in one item. Finding the commit (reproduce, bisect) is cut from fixing and holding it only by the story's own text, although the fix scope is "unknown until the bisect" and the held figure is "which depends on the cause". The acceptance at line 13 nevertheless names "the exact figure of D5" unconditionally, so wave placement and the parallel-safety check cannot be done for the fix half. The seam is the bisect's named commit. Close it by splitting into a find story (fixture, script, named commit) and a fix-and-hold story with `depends_on` on the find story, or by saying in the body that the story's scope is re-planned after the bisect. — <local path> p1-decisions.md:32-33, p1-acceptance.md:13-14.

2. story:commands-as-fast-as-0-25 — its "Held" acceptance reads `task check:kpi`, the runtime lane, `kpi/baseline/runtime.json` and `figures.rs`. Those are produced by `story:kpi-runtime-figures` and `story:kpi-ratchet-check`, and the store holds only `informed_by` to the first and nothing to the second. The producers are already merged (`5eba9f73c merge U3`; ratchet-check is `implemented`), so a `depends_on` edge to `story:kpi-runtime-figures` states the order that already holds. — `aep plan artifact graph` (`story:commands-as-fast-as-0-25 -> story:kpi-runtime-figures [informed_by]`), p1-acceptance.md:13-14, p1-scope.md:9-11.

3. story:view-filter-on-an-omitted-parameter — its tests change `test.workspace.tests`, which `story:kpi-test-figures` creates in `kpi/baseline/test.json` and holds exactly. A branch that adds tests must take the new count into that file in the same change, and two branches that each add tests conflict on that line. Neither the p2 scope nor an edge says whether p2 lands before `story:kpi-test-figures` (nothing to take) or after it (it takes the count). This is the shared-file trade-off: either order p2 after `story:kpi-test-figures` with `depends_on`, or land it before and state so. The same shared-file question applies to the `CHANGELOG.md` line that all four kpi stories and both p-stories add. — p2-scope.md:14-16, `aep plan artifact show story:kpi-test-figures` lines 72 and 155, `aep plan artifact show story:kpi-build-figures` line 78.

4. story:commands-as-fast-as-0-25 — same shared state as finding 3. The in-process served-path test of D5 and the fixture tests add to `test.workspace.tests` in `kpi/baseline/test.json`, a file its scope omits. Its collision line names only `kpi/baseline/*` and the catalogue table, with `story:kpi-test-figures` and `story:kpi-build-figures`. The scope names the file and states the order against `story:kpi-test-figures`. — p1-scope.md:9-15, `aep plan artifact show story:kpi-test-figures` line 72.

5. story:view-filter-on-an-omitted-parameter — its last acceptance reads "every view of the fixture" with no fixture named. If it means p1's `served-mix`, which D2 gives "a view with an `Optional` filter parameter", then p2 reads state p1 creates and no edge records it. p2 also changes the answer of that omitted-parameter read from 501 to 400 on the path p1's benchmark may time. Name the fixture, and if it is `served-mix` add `depends_on` to story:commands-as-fast-as-0-25 (or have p1's mix always send the parameter). — p2-acceptance.md:22, p1-decisions.md:11.

What I read:
- 6 artifacts through `aep plan artifact show`: p1, p2, and the four wave-51 kpi stories. I also read `story:kpi-runtime-figures` and `story:kpi-ratchet-check` for their status and scope.
- The 10 plan files.
- `aep plan artifact relations`, `graph` (4005 lines) and `validate` (`valid`).
- The tree at `c9fd6c7ba`: `figures.rs`, `kpi/baseline`, `ess/kpi`, and line 89 of `scripts/kpi-catalogue.adversary-test.sh`.

Graph walk:
- I walked the edges of all 7 stories, including those to `story:kpi-ratchet-check`, `story:macos-lanes-within-budget`, `story:docs-page-check-cached`, `story:view-filter-on-optional-field` and `vision:spindle`, so I walked outside the set.
- There is no cycle and no serialising chain. p1 and p2 each have only `serves` and `informed_by` edges.
- 5 acceptance reads were traced to a producer in the set or in wave 50: `task check:kpi`, the runtime lane, `runtime.json`, `figures.rs`, and p2's "fixture". 0 of the 5 have a `depends_on` edge (p1 has one `informed_by` edge). The producers of `task check:kpi`, `runtime.json` and `figures.rs` are merged.

What I could not establish, and what is out of my lane:
- I did not establish whether the `served-mix` fixture compiles under the 0.25.0 ESS. That is for the implementor.
- Out of lane (acceptance): p2-acceptance.md:22 says "no path … answers 501", but p2-decisions.md:13 and p2-acceptance.md:16 keep 501 for other unknown filters, such as an `Optional` row field. A view with an omitted parameter and an unguarded row-field filter would fail the test as written.
- Out of lane (acceptance): p1-acceptance.md:13 requires a recorded exact figure unconditionally, while p1-decisions.md:38 says the wall median is "not gated".
- Out of lane (parallel-safety): the store bodies of the two drafts differ from the plan files. The store's p1 outcome puts a benchmark in the test step. I judged the plan files, as the brief says.
- Out of lane (parallel-safety): the kpi stories say the catalogue table count is 35 (`kpi-catalogue.adversary-test.sh` line 89), but the tree holds 37.
- Shared files with the four kpi stories: `CHANGELOG.md` (all of them), `kpi/baseline/test.json` (kpi-test-figures, kpi-build-figures, kpi-runtime-figures), and the catalogue table in `scripts/kpi-catalogue.adversary-test.sh` (the other four stories add to it conditionally; p1 conditionally via D5). p2 shares no code file with them.

```findings
- file: <local path>
  line: 7
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:commands-as-fast-as-0-25 holds two things in one item: finding the commit (reproduce, bisect) and fixing and holding it; the fix scope is unknown until the bisect and D5's figure depends on the cause, yet the acceptance names an unconditional exact figure, so the seam is the named commit; split into a find story and a fix-and-hold story with depends_on, or state that scope is re-planned after the bisect"
- file: <local path>
  line: 13
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:commands-as-fast-as-0-25's Held acceptance reads task check:kpi, the runtime lane, kpi/baseline/runtime.json and figures.rs, which story:kpi-runtime-figures and story:kpi-ratchet-check produce, with only an informed_by edge to the first and none to the second; add depends_on to story:kpi-runtime-figures"
- file: <local path>
  line: 14
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:view-filter-on-an-omitted-parameter adds tests that change test.workspace.tests in kpi/baseline/test.json, created and held exactly by story:kpi-test-figures, and its scope and edges do not say whether it lands before (nothing to take) or after (takes the count) that story; name the file and the order, with depends_on story:kpi-test-figures if after; CHANGELOG.md is likewise shared with all four kpi stories"
- file: <local path>
  line: 9
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:commands-as-fast-as-0-25 adds a served-path test and fixture tests that change test.workspace.tests in kpi/baseline/test.json, which its scope omits and whose collision line does not name; list the file and state the order against story:kpi-test-figures"
- file: <local path>
  line: 22
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:view-filter-on-an-omitted-parameter's last acceptance reads 'every view of the fixture' with no fixture named; if it is the served-mix fixture that story:commands-as-fast-as-0-25 creates (p1-decisions.md:11 gives it an Optional filter view) the read of produced state has no depends_on edge and p2 changes that path's answer from 501 to 400; name the fixture, and add depends_on if it is served-mix"
```
