---
format: aep.planning-md/3
id: review-result:wave59-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 59
relations:
- reviews: story:trace-nouns-specified
revision: 1
---
needs-revision

story:trace-nouns-specified — the acceptance's two lists of broken rules disagree. `problems` is said to hold "one line per broken rule of D3, D5, D6 and D8", but the mutant list has no case for most D8 parent rules, for a `binding` span starting before its parent, for `source` on a non-`external` span, or for a store span whose `kind` is not `entity` or `event`. Those rules can go unimplemented and every listed case still passes. Fix: add a mutant per rule, or narrow the claim to the mutants listed. — .engineering/planning/story/trace-nouns-specified.md:229-238, with the rules at :162-171 and :139-148

story:trace-nouns-specified — "each mutant of the fixture gives exactly one problem naming its rule" does not say which span each mutant changes, so the check cannot be repeated. "A command span ending after its parent" also breaks "a span outside the root" when the parent is the ingress span, as it is for `OpenMatch`. "No spans" also leaves D8's "exactly one span … has no parent" unmet. Fix: name the mutated span for the timing mutants, or say these two cases may give two lines and state which. — .engineering/planning/story/trace-nouns-specified.md:231-238

story:trace-nouns-specified — the drift-check bullet reads the same before and after the work, and half of it has no command. `check:the_generated_types_have_no_drift` passes before the change, so "Before, the drift check fails on the changed domain" describes a half-done state, not the starting one. The sentence "`types.rs` and `types.ts` define `Trace`, `Span`, … `TraceFormat`" is not tied to any check, and the TypeScript side is checked only for `RequestRecord.trace_id` through `requestLogShape` (:249-254). Fix: split it into a guard (the drift check passes) and a checkable transition (the Rust types by the `trace_nouns` compile, the TypeScript names by a named grep or a `vue-tsc` import). — .engineering/planning/story/trace-nouns-specified.md:211-215

story:trace-nouns-specified — the Documents scope entries have no acceptance case. They are the `docs/design/observe.md` § 9 and § 10 edits, the `AGENTS.md:22` row and the `CHANGELOG.md` entry. The only matching check is `task docs-check`, a guard that does not fail when these edits are missing (it covers generated pages and status items, `Taskfile.yml:387-390`). Lifting the three exclusions is part of the story's stated Why (:43-54), so the story could be closed without it. Fix: add one observable check, such as a grep that `docs/design/observe.md` § 9 no longer calls tracing "a later story" and § 10 names `Trace`, or drop the document edits from scope. — .engineering/planning/story/trace-nouns-specified.md:299-307

What I read: 1 artifact, the draft body at `w59/plan/trace-nouns-specified.md`. I checked these against the tree at aa7511ea4:
- `Taskfile.yml` lines 7, 358, 387-390 and 431-476.
- `observe.rs:380` and `:571-600`.
- `console_pages.rs` `variants` and `ir`.
- `ui/src/api/types.test.ts:107-124` and `conform.ts:23-26`.
- `RequestRecord`, `MetricLabel` and `MetricLabelKind` in `observe.yaml`.
- The rally bindings in `examples/rally/ess/components.yaml:74-99`.
- The `operation` values in the committed request fixtures.

Not run: the `aep plan artifact` verbs, because the brief gave the body as a file.

What I could not establish:
- Whether the measured claims hold: `validate-bundle` not enforcing the length, `level != queue`, `spans.count >= 1` or invariants, the 8 new schema files, and the 5 of 5 request logs. I did not run ESS there.
- Whether `docs-check` also covers prose in `docs/design/observe.md`.

Out of my lane: the Confidence line (:345) admits the rule set may be incomplete, which is the scope critic's concern. D8's consequence for `story:request-span-tree` (:175-177) is a coupling matter for the design critic.

```findings
[
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 229, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "`problems` is said to hold every broken rule of D3, D5, D6 and D8 (:229), but each_broken_rule_is_named has no mutant for a wrong parent level, a binding span starting before its parent, source on a non-external span, or a store kind other than entity or event, so those rules can go unimplemented and every case still passes"},
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 231, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "\"each mutant of the fixture gives exactly one problem\" does not name the mutated span, and 'a command span ending after its parent' also breaks 'a span outside the root' when the parent is the ingress span, and 'no spans' also leaves 'exactly one span has no parent' unmet, so exactly-one cannot be repeated"},
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 211, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the drift check passes before and after the work, so 'Before, the drift check fails on the changed domain' names a half-done state, and the claim that types.rs and types.ts define the nine names is tied to no command, the TypeScript side being checked only for RequestRecord.trace_id"},
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 299, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the Documents scope (observe.md § 9 and § 10, the AGENTS.md row, the CHANGELOG entry) has no acceptance case; task docs-check is a guard that does not fail when these edits are missing, so the lifted exclusions of :43-54 could be unmet and the story closed"}
]
```
