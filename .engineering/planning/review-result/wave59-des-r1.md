---
format: aep.planning-md/3
id: review-result:wave59-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 59
relations:
- reviews: story:trace-nouns-specified
revision: 1
---
approve

The shape holds. This is one spec story that adds nothing a run answers. The nouns, the `RequestRecord.trace_id` field, the fixtures and the rule checker all land together, so none of it is a split abstraction or a horizontal slice. The fixtures and the validators demonstrate it end to end. Three notes follow, none of which blocks.

1. **Hidden dependency, recorded nowhere, with no cost today.** I traced 4 reads of state another artifact produced. None of the 4 has a `depends_on` edge, but every producer is `implemented`, so the order is already satisfied.
   - The acceptance `trace_nouns::the_span_levels_are_metric_levels` (`.engineering/planning/story/trace-nouns-specified.md:242-244`) reads `ess/fixtures/observe/metrics/families.json`. It needs a `histogram` family in `seconds` at `ingress`, `command`, `store`, `view`, `binding` and `external`.
   - Those families come from `story:store-and-kernel-durations`, `story:view-read-families` and `story:binding-external-timer-durations`, plus `ingress` and `command` from earlier families stories.
   - D6 (`:139-149`) also takes its label values from those same families.
   - The graph (`aep plan artifact graph`) shows only `observe-label-vocabulary`, `console-pages-specified` and the epic `informed_by` edge. The Relations paragraph (`:28-29`) says "both are implemented" and omits the other three.
   - Closing it is three `depends_on` edges, from this story to each of those three.
   - The two edges it does name are justified by the reads: the IR loader comes from `console_pages.rs` and the label vocabulary from `observe-label-vocabulary`. I counted 6 reads in total, 2 recorded by an edge and 4 not.

2. **The 4th consumer is missing from Relations.** `story:console-span-waterfall` has `depends_on story:trace-nouns-specified` in the store.
   - It reads `ess/fixtures/observe/traces/` and the flat, parent-linked list shape (`console-span-waterfall` outcome, `request-span-tree` and the nouns fixture).
   - The nouns support it: D2, D8 and the `traces/` fixture directory serve its waterfall. The edge exists, so this is not a defect.
   - `:30-31` names only 3 consumers. Add the fourth so a later change to the fixture shape, such as the `:324-330` collision list, sees it.

3. **The `Trace` noun cannot tell a whole answer from a part, and the checker has no part mode.**
   - D8 (`:170-171`) allows a `binding` span's parent to be held by another process. Yet `each_broken_rule_is_named` (`:229-238`) makes "a second span without parent" and "a parent no span has" problems unconditionally, and `problems(trace, ir)` takes no completeness argument (`:190-193`).
   - `story:request-span-tree` reuses `problems`. `story:trace-crosses-processes` (`trace-crosses-processes.md:37-42`) answers a part and needs the other branch of D8.
   - Today the fix is additive: `problems` gains a parameter or a sibling function. But nothing in `Trace` marks which kind it is, and the checker's partial branch is unspecified.
   - Either state in D8 that a part is a `Trace` the reader recognises by its root's parent being absent from the list, and that `problems` grows a partial branch in that later story, or leave it as is and accept the refresh. Both options are cheap.

Out of my lane: I did not judge whether each acceptance line is checkable, whether the story covers the epic, or whether the wave can run beside others. The Would-collide list (`:318-330`) and the cited line numbers belong to the scope and parallel-safety critics. `aep plan artifact validate` reports `valid`; its only warnings are old unresolved review results, which are not findings.

Part 3 of the report: I walked 22 declared edges across `story:trace-nouns-specified`, `story:request-span-tree`, `story:otlp-trace-export`, `story:trace-crosses-processes`, `story:console-span-waterfall`, the epic and the four family stories. I went outside the set. I found no cycle, and no chain that serialises the set.

```findings
[
  {
    "file": ".engineering/planning/story/trace-nouns-specified.md",
    "line": 28,
    "category": "design",
    "severity": "note",
    "verdict": "approve",
    "origin": "introduced",
    "message": "Hidden dependency, no cost today: the acceptance at :242-244 and D6 (:139-149) read ess/fixtures/observe/metrics/families.json (histogram families in seconds at ingress, command, store, view, binding, external), produced by story:store-and-kernel-durations, story:view-read-families and story:binding-external-timer-durations. All three are implemented and no depends_on edge records them; the graph shows only story:observe-label-vocabulary and story:console-pages-specified. Add depends_on edges to those three."
  },
  {
    "file": ".engineering/planning/story/trace-nouns-specified.md",
    "line": 30,
    "category": "design",
    "severity": "note",
    "verdict": "approve",
    "origin": "introduced",
    "message": "Relations name three consumers, but story:console-span-waterfall also depends_on this story in the store and reads ess/fixtures/observe/traces/ and the flat parent-linked list. Name it so a later change to the fixture or to D2/D8 sees it."
  },
  {
    "file": ".engineering/planning/story/trace-nouns-specified.md",
    "line": 170,
    "category": "design",
    "severity": "note",
    "verdict": "approve",
    "origin": "introduced",
    "message": "D8 lets a process answer part of a trace (a binding span whose parent another process holds), but the Trace noun has no marker for a part and problems(trace, ir) (:190-193, mutants :229-238) has no partial mode: 'a parent no span has' and 'a second span without parent' are problems unconditionally. story:trace-crosses-processes will need the partial branch. State that the later story adds it, or say how a reader recognises a part."
  }
]
```
