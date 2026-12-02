---
format: aep.planning-md/3
id: approval-record:wave61-approval
kind: approval-record
status: accepted
title: 'Wave 61: a traced run exports its traces over OTLP'
relations:
- decides: story:otlp-trace-export
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-12-02T01:10:07Z", actor: "human:operator", revision: 2}
---
Wave 61 takes `story:otlp-trace-export` (U1) of `epic:runtime-observability-depth`, the third story of the tracing set the operator accepted on 2026-12-01 (decision D58 A). Its dependency `story:request-span-tree` is implemented. The coordinator approved it on 2026-12-02 under the owner's standing order that spindle keeps moving with its planned features.

Plan review: the body was refreshed against 9a5d8cf6 (wave 60 integrated) and judged by four critics. Round 1: design and parallel safety approved; acceptance asked for a case reading the `sent` count, cases for a non-2xx answer, a timeout and recovery, and a fixed OTLP/JSON envelope; scope found that export from `run --component` had no owner. Round 2: acceptance and scope approved. `story:trace-crosses-processes` records that its refresh takes component-process export.

Decisions taken with the plan, each the plan's default: OTLP/HTTP with JSON written by hand and posted through the existing call code, adding no crate (D1 A); an `[observe] otlp_traces` setting naming an `[http.<call>]` table, with `--observe-traces` (D2 A); one resource per component, span kinds, status and `spindle.*` attributes from the span's labels, the W3C ids unchanged (D3 A); `dropped_spans` as the attribute `spindle.dropped_spans` on the trace's first span (D4 A); one exporter thread per run, a hand-off that never waits, a queue bounded by the request ring, batches of at most 64, a failed batch dropped with a doubling pause (D5 A); a family `spindle_trace_exports_total{exported}` counting traces (D6 A); the hand-off and counts in `spindle-ingress`, the mapping and thread in `spindle-cli` (D7 A); every recorded trace exported (D8 A).
