---
format: aep.planning-md/3
id: review-result:wave59-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 59
relations:
- reviews: story:trace-nouns-specified
revision: 1
---
needs-revision

story:trace-nouns-specified — The `S1`'s `kind` `console`, keeping its `name`, `domain` and `component` mutant is listed as giving R20 alone, but no rule says R18, R19 and R21 skip a `console` span. R18 reads "`name` is declared in the IR as its `kind` says" and R21 reads "`domain` is the domain of what `name` names". Both fire on a `console` span that still carries `name` `rally.table.OpenMatch`, which breaks "exactly the lines listed". Fix: add "R18, R19 and R21 are not checked on a `console` span" to the R16 sentence. — .engineering/planning/story/trace-nouns-specified.md:277 and :355 (R20 at :283-284)

Round 1 findings, each checked against the revised body:
- **Mutants:** every R1 to R21 now has a mutant, and each names its span (`S1` to `S9`). I worked the 27 mutants against the fixture table arithmetically. All but the R20 one give the lines listed. That includes R11 (`S8` ending at 1600), R12 (`S3` ending at 560), R13 (`S6` starting at 30) and the combined R7/R9 line.
- **Drift check:** it is now named a guard, "passes before too", with the Rust names tied to the `trace_nouns` compile failure. The TypeScript names are tied to `vue-tsc` on `ui/src/api/types.ts` and a new vitest case.
- **Documents:** `the_documents_say_traces_are_specified` is a checkable transition. In the tree at aa7511ea4:
  - `docs/design/observe.md` has "is a later story" once inside § 9 (`## 9.` to `## 10.`, five lines in).
  - The `ess/` row of `AGENTS.md` holds neither `` `Trace` `` nor `traces/`.
  - `CHANGELOG.md` and `docs/design/observe.md` hold no `spindle.observe.Trace`, and the design document no `spindle-trace/1`.

What I read: 1 artifact, the revised body of `trace-nouns-specified.md` in full (513 lines). I checked these in the tree at aa7511ea4:
- `AnswerSource` variants, and the rally components and bindings (`components.yaml`).
- `served-review`'s system (component `probe`) and `topology.rs:542-544` (`probe.review.Submit/flagged`).
- `ui/src/api/types.ts` exports, `files(` in `types.test.ts`, and `topologyShape` at `shapes.ts:284`.
- The § 9 and § 10 headings, the `AGENTS.md` row and `CHANGELOG.md`.

What I could not establish:
- The ESS measurements (8 new schema files, 5 of 5 request logs, which constraints `validate-bundle` skips). I did not run ESS.
- Whether the fixture's start and duration figures satisfy R11 to R13 once written. I checked them by hand against the table.

Out of my lane: the new `depends_on` relations for the coordinator to record (:67-70) belong to the design and scope critics.

```findings
[
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 277, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the mutant 'S1's kind console, keeping its name, domain and component' is listed as giving R20 alone (:355), but no rule says R18, R19 and R21 skip a console span (R18 reads 'name is declared in the IR as its kind says', R21 'domain is the domain of what name names'), so 'exactly the lines listed' cannot be repeated; the R16 sentence should add that R18, R19 and R21 are not checked on a console span"}
]
```
