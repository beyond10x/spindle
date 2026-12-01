---
format: aep.planning-md/3
id: approval-record:wave59-approval
kind: approval-record
status: accepted
title: 'Wave 59: the trace and span nouns are specified in spindle.observe'
relations:
- decides: story:trace-nouns-specified
- decides: story:loaded-runner-writer-verdict-flake
revision: 3
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T19:37:36Z", actor: "human:operator", revision: 2}
---
Wave 59 takes `story:trace-nouns-specified` (U1) of `epic:runtime-observability-depth`. The operator accepted the tracing set on 2026-12-01 with this story first (decision D58 A): `story:request-span-tree`, `story:otlp-trace-export` and `story:trace-crosses-processes` follow in later waves, each through its own plan critics. Its dependencies `story:observe-label-vocabulary`, `story:console-pages-specified`, `story:store-and-kernel-durations`, `story:view-read-families` and `story:binding-external-timer-durations` are implemented.

Plan review: the body was refreshed against aa7511ea4 (wave 58 integrated) and judged by four critics. Round 1: design and scope approved; acceptance asked for a mutant per rule the checker claims, a named span per mutant, the drift check as a guard with a checkable transition, and a case for the documents; parallel safety asked for the stories sharing `docs/design/observe.md`, `AGENTS.md`, `CHANGELOG.md` and the test module list, and for the full scope in the store. Round 2: parallel safety approved; acceptance asked that the name, component and domain rules skip a `console` span. Round 3: acceptance approved.

Decisions taken with the plan, each the plan's default: one new root `Trace` in `spindle.observe` and an optional `trace_id` on `RequestRecord` (D1 A); a flat list of spans with parent ids (D2 A); ids in W3C Trace Context's form, 32 and 16 lowercase hexadecimal digits (D3 A); Spindle's field names, `start_us` and `duration_us` in microseconds (D4 A); a new `SpanLevel` enum whose words are `MetricLevel` words (D5 A); the label vocabulary on each span, `access` only at `store` and `source` only at `external` (D6 A); `SpanResult` `ok`, `refused` or `failed` (D7 A); a span's parent is the span that caused it, and a part of a trace one process answers is recognised by its root's parent missing from the list (D8 A); `spindle-requests/1` stays the request format (D9 A); two hand-written fixtures and one test module hold the rules the schema cannot (D10 A).

Wave 59 also takes `story:loaded-runner-writer-verdict-flake` (U2), a defect of the PostgreSQL lane: `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay` failed on CI runner load twice, on pull request 145 and on the release pull request 160, with 5 idle and 5 reading commands where it needs 10. The coordinator added it to the wave on 2026-12-01 under the rule that a gate failing on runner spread is a defect of the measure, fixed in the measure and not by a rerun.

Plan review of U2: the body was refreshed against 3f2f1d45 (wave/59 with U1 merged) and judged by four critics. Round 1: scope approved; acceptance asked for a reader of the exact command count, an observed count of the loans before the deadline and a check of the changelog entry; design asked for the same loan count, since the loans are written before the host opens; parallel safety asked that `CHANGELOG.md` be named as shared with U1 and that the diff guard name its base. Round 2: acceptance, design and parallel safety approved.

Decisions taken with U2, each the plan's default: the loans are written into the store before the host opens, so the deadline bounds only the measured blocks (D1 A); the loaded case also runs at twice `LOADED` (D2 A); the comparison's bound and the block counts stay (D3 A); one `### Fixed` entry in `CHANGELOG.md` (D4 A).
