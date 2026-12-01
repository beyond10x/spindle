---
format: aep.planning-md/3
id: approval-record:wave59-approval
kind: approval-record
status: accepted
title: 'Wave 59: the trace and span nouns are specified in spindle.observe'
relations:
- decides: story:trace-nouns-specified
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T19:37:36Z", actor: "human:operator", revision: 2}
---
Wave 59 takes `story:trace-nouns-specified` (U1) of `epic:runtime-observability-depth`. The operator accepted the tracing set on 2026-12-01 with this story first (decision D58 A): `story:request-span-tree`, `story:otlp-trace-export` and `story:trace-crosses-processes` follow in later waves, each through its own plan critics. Its dependencies `story:observe-label-vocabulary`, `story:console-pages-specified`, `story:store-and-kernel-durations`, `story:view-read-families` and `story:binding-external-timer-durations` are implemented.

Plan review: the body was refreshed against aa7511ea4 (wave 58 integrated) and judged by four critics. Round 1: design and scope approved; acceptance asked for a mutant per rule the checker claims, a named span per mutant, the drift check as a guard with a checkable transition, and a case for the documents; parallel safety asked for the stories sharing `docs/design/observe.md`, `AGENTS.md`, `CHANGELOG.md` and the test module list, and for the full scope in the store. Round 2: parallel safety approved; acceptance asked that the name, component and domain rules skip a `console` span. Round 3: acceptance approved.

Decisions taken with the plan, each the plan's default: one new root `Trace` in `spindle.observe` and an optional `trace_id` on `RequestRecord` (D1 A); a flat list of spans with parent ids (D2 A); ids in W3C Trace Context's form, 32 and 16 lowercase hexadecimal digits (D3 A); Spindle's field names, `start_us` and `duration_us` in microseconds (D4 A); a new `SpanLevel` enum whose words are `MetricLevel` words (D5 A); the label vocabulary on each span, `access` only at `store` and `source` only at `external` (D6 A); `SpanResult` `ok`, `refused` or `failed` (D7 A); a span's parent is the span that caused it, and a part of a trace one process answers is recognised by its root's parent missing from the list (D8 A); `spindle-requests/1` stays the request format (D9 A); two hand-written fixtures and one test module hold the rules the schema cannot (D10 A).
