---
format: aep.planning-md/3
id: review-result:wave60-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 60
relations:
- reviews: story:request-span-tree
revision: 1
---
approve

Every trace promise in the epic is claimed exactly once. Nothing in the body reaches past the epic's text or into its exclusions.

What I read: 5 artifacts. I used `aep plan artifact show` for `epic:runtime-observability-depth`, `story:trace-nouns-specified`, `story:otlp-trace-export`, `story:trace-crosses-processes`, `story:console-span-waterfall` and the store copy of `story:request-span-tree`. I also ran `aep plan artifact graph`, and I read the plan body and the three story files in the wave-59 tree. I wrote the promise list from the epic before reading the body.

Promises extracted from the epic: 6. All 6 trace to an item.
- "opt-in traces: one span tree per request" (`.engineering/planning/epic/runtime-observability-depth.md`, Outcome): claimed by this story's Outcome and its spans cases.
- "its trace id in the request log": claimed by `the_record_names_its_trace`.
- Acceptance "With `--observe-traces`, an `OpenMatch` request's record carries a trace id whose span tree the run answers": claimed by `an_open_match_has_its_spans` and `the_record_names_its_trace`.
- "export over OTLP": `story:otlp-trace-export`, named in "Not in this story".
- "a trace that follows an event from one component process to another": `story:trace-crosses-processes`, named in "Not in this story".
- Domain first, "a trace and a span have no home … drafted by `story:trace-nouns-specified`": delivered in wave 59.

The epic's exclusions hold. The story persists no traces across a restart. It keeps its tick, seed, timer and queue spans out, and it draws no page. The `ui/src/api/shapes.ts` change is a type-conformance edit, not a page.

No two items claim one outcome. `story:console-span-waterfall` only reads the route and `traceShape`, and the story's "Would collide with" section already says it shares no write.

What I could not establish, none of it setting the verdict:
- The `--component` refusal in D4 A (story body line 179) says `story:trace-crosses-processes` lifts it. That story's Scope lists neither `cli.rs` nor `--observe-traces` on `run --component`. Its own critics should take that handoff.
- `dropped_spans` is a bound the epic does not ask for. It is an additive field that trace-nouns' Confidence foresaw, and the body's "Changes from the draft" records it as a deliberate decision. `story:otlp-trace-export` does not yet say how it maps `dropped_spans`.
- The store copy of `story:request-span-tree` is older: its scope lists `port.rs`, which the body now says is not changed, and its relations include `story:view-read-families` and `story:queue-families`, which the body does not use. The brief already says the body overrides the draft, so I did not count this.
- Whether the acceptance cases are checkable, whether the design holds together, and parallel safety belong to the other critics.

```findings
[]
```
