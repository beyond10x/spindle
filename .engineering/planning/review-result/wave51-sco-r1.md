---
format: aep.planning-md/3
id: review-result:wave51-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 51
relations:
- reviews: story:view-filter-on-an-omitted-parameter
revision: 1
---
needs-revision

p1-decisions.md — a standing release-notes duty is promised in D5 and appears in no outcome, acceptance or scope entry — <local path>
- The bullet says "The wall median of `scripts/served-mix.sh` is recorded in the release notes of each release".
- That is a new duty on every future release.
- It is not in p1's outcome (p1-outcome.md:1-6) or its acceptance (p1-acceptance.md:4-16).
- Its files are not in p1-scope.md:4-15. `.github/workflows/release.yml` holds no "notes" match at HEAD.
- `vision:spindle` asks for nothing of the kind.
- Either drop the bullet or give it an outcome line, an acceptance line and a scope entry.

p1-outcome.md — the outcome promises that "the same slowdown fails a pull request", but D5 gates a figure only if the cause is countable, with no fallback and no acceptance for the uncountable case — p1-outcome.md:4-6
- D5 says "which depends on the cause" and names allocations, store calls or log calls per request (p1-decisions.md:32-37).
- It also rules out a wall-time test.
- If the cause is neither a count nor a call, the promise is narrowed silently.
- The "Held" acceptance (p1-acceptance.md:13-15) has no exit for that case. The "Fixed" acceptance has one in D6 (p1-acceptance.md:12).
- Name the exit in the outcome and the acceptance, for example "or the story states that no exact figure moves with the cause and what holds it instead".

p2-acceptance.md — the last bullet promises "no path" answers 501 and goes past the outcome. It also conflicts with D3 (the contradiction is out of my lane) — p2-acceptance.md:22-23
- The outcome covers a filter that compares with the omitted `Optional` parameter (p2-outcome.md:1-3).
- D3 keeps `501` for a filter that is unknown for any other reason (p2-decisions.md:13), and acceptance line 16-17 repeats it.
- The bullet reads "every view of the fixture with each `Optional` parameter left out". A view that has an unguarded `Optional` row field and an unrelated `Optional` parameter would still answer `501` and fail the bullet.
- Restrict the bullet to views whose filter names the omitted parameter.

**Shared files, named as the brief asked:**
- **`CHANGELOG.md`.** p1 (p1-scope.md:13) and p2 (p2-scope.md:16) both add an entry. `story:kpi-test-figures`, `kpi-build-figures`, `kpi-docs-figures` and `kpi-ci-job-figures` each add "one line" to it. p2-scope.md:17 says it collides with none of them, which is wrong for this file.
- **The adversary table and its count check.** All four kpi stories edit `scripts/kpi-catalogue.adversary-test.sh`, and the count check is at line 89 (`-eq 37` at HEAD). p1 (p1-scope.md:11) touches the same table and count if D5 needs a new figure.
- **p1's collision list is incomplete.** It names only the test and build stories and `kpi/baseline/*` (p1-scope.md:14-15). `kpi-docs-figures` and `kpi-ci-job-figures` also edit the table, and none of the four edits `kpi/baseline/runtime.json`.
- Those two collisions are for the parallel-safety critic. They do not set my verdict.

**What I read:** 4 artifacts from the store, plus 10 plan files.
- Commands: `aep plan artifact show` for `vision:spindle`, `story:commands-as-fast-as-0-25`, `story:view-filter-on-an-omitted-parameter` and the four kpi stories, and `aep plan artifact graph`.
- Tree reads at HEAD: `scripts/kpi-catalogue.adversary-test.sh`, `view.rs`, `answer.rs`, `target.rs`, `.github/workflows`, and the existence of the runtime-lane files.
- I extracted 5 promises from `vision:spindle`: the outcome sentence and O1 to O4.
- I traced 2 of the 5, both to the same sentence: "executes the model's commands, guards, events and bindings".
- The other three are not claimed. That is expected for two bug-fix stories and the vision is served by many other items.
- Reach beyond the parent: only the items above. Duplicate claims: none, since p1 and p2 are disjoint. A sentence in the parent that names p1 or p2 does not exist, because the parent is a vision.

**What I could not establish:**
- The `status.rs` path for p2 is `crates/spindle-docs/src/status.rs`. p2-scope.md:12 marks it "inferred", which is honest, and I did not check that file's contents.
- The store bodies of p1 and p2 (revision 1) differ from the plan files. For example, p1's store body promises a benchmark inside the test step. I judged the plan files as instructed.
- Whether the benchmark in p1 can reproduce the slowdown is for the acceptance and design critics.

```findings
- file: <local path>
  line: 38
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D5 adds a standing duty to record the served-mix wall median in each release's notes; no outcome, acceptance or scope entry claims it and the parent did not ask for it"
- file: <local path>
  line: 4
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the outcome promises the same slowdown fails a pull request, but D5 gates a figure only when the cause is countable and neither the outcome nor the Held acceptance names an exit for the case where it is not"
- file: <local path>
  line: 22
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the last bullet asserts no 501 for every view with each Optional parameter omitted, which is wider than the outcome (a filter comparing with the omitted parameter) and conflicts with D3's kept 501 for other unknown filters"
```
