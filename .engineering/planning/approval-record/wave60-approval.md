---
format: aep.planning-md/3
id: approval-record:wave60-approval
kind: approval-record
status: accepted
title: 'Wave 60: an observed run keeps one span tree per request'
relations:
- decides: story:request-span-tree
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T22:51:40Z", actor: "human:operator", revision: 2}
---
Wave 60 takes `story:request-span-tree` (U1) of `epic:runtime-observability-depth`, the second story of the tracing set the operator accepted on 2026-12-01 (decision D58 A). Its dependencies `story:trace-nouns-specified`, `story:store-and-kernel-durations`, `story:binding-external-timer-durations`, `story:view-read-families` and `story:queue-families` are implemented. The coordinator approved it on 2026-12-01 under the owner's standing order that spindle keeps moving with its planned features.

Plan review: the body was refreshed against ff2b35a4 (wave 59 integrated) and judged by four critics. Round 1: scope and parallel safety approved; acceptance asked that the 404 case be a guard and that the family case claim only what a count shows; design found that an envelope staged by one request can be delivered under a later request's collector and asked that a span handle carry its arming, with a case on that path. Round 2: acceptance and design approved.

Decisions taken with the plan, each the plan's default: the host opens command and binding spans and each staged envelope keeps the span of the command that staged it, as a handle of arming and index (D1 A); one collector per thread, armed only while it answers a request, allocating nothing when off (D2 A); span times from one monotonic clock measured from the request's head read (D3 A); `--observe-traces` requires `--observe` and is refused beside `--component`, `--stdin`, `--front` and `--scenario` (D4 A); every recorded request keeps its trace until its record leaves the ring, at most 256 spans a trace (D5 A); `Trace` gains an optional `dropped_spans`, the format stays `spindle-trace/1` (D6 A); `problems` stays in the `trace_nouns` cases (D7 A); trace ids are random 128-bit values and span ids a random base plus an index (D8 A).
