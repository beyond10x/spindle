---
format: aep.planning-md/3
id: review-result:wave60-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 60
relations:
- reviews: story:request-span-tree
revision: 1
---
needs-revision

**Findings**

story:request-span-tree — D1 A stores the staging command's open span in `staged_by` and has `invoke` open the binding span from it, but a `staged_by` entry can outlive the request whose collector it points into, and the body names no guard against a stale parent. `settle_here` returns early on `self.invoke(&envelope, report)?` and leaves the other in-flight envelopes and their `staged_by` entries. `discard` clears them only on the runaway path. A later request, tick or seed entry then delivers them. On an unarmed thread the stale handle opens a span nobody collects. Under a later request's collector it can resolve to another request's span index, which would break R9 and R12 on a trace the story says always passes `problems`. The body should say that a span handle carries its arming's identity, and that a stale or foreign parent yields no span. A case should also drive the early-return path — .engineering/planning/story/request-span-tree.md:139-146, crates/spindle-host/src/host.rs:2905, crates/spindle-host/src/host.rs:3252-3262

**What I read**
- 7 artifacts: this story's draft in the store, its body at the scratch path, `story:console-span-waterfall`, `story:otlp-trace-export`, `story:trace-crosses-processes`, and the four duration/queue stories it depends on.
- Commands: `aep plan artifact show/relations/graph/validate`, plus reads of `host.rs`, `listener.rs`, `observe.rs`, `router.rs`, `counters.rs`, `port.rs`, `decisions.rs` and `trace_nouns.rs` at ff2b35a4.
- The citations I checked (`host.rs:1012`, `:2867`, `:2905`, `:3187`, `listener.rs:1119-1120`, `trace_nouns.rs:220`) hold.

**Set shape**
- I walked about 25 declared edges, including edges to artifacts outside the set (both consumers, the console story, the four dependency stories). I found no cycle.
- The story's five `depends_on` edges (trace nouns plus four duration and queue stories) are recorded. All four duration and queue stories are `implemented`, and `story:trace-nouns-specified` reads `active` as expected.
- I traced six acceptance reads to a producer: `problems` and the trace fixture, and the four duration families. All six have an edge.
- `story:otlp-trace-export` and `story:trace-crosses-processes` both carry `depends_on story:request-span-tree`, so the consumer edges are recorded.
- `story:console-span-waterfall` reads the trace route and `traceShape`, but its tests run on the trace-nouns fixture. A missing edge to this story is correct.
- `aep plan artifact validate` reports `valid`; it lists only old review-result notices.

The slice is vertical. It runs from flag to collector, host, ingress route, spec, UI shape and docs. `dropped_spans` sits beside the bound that needs it, so I found no split abstraction or chain.

**Not established, or outside my lane**
- Acceptance lane: `each_span_is_one_sample_of_its_family` equates a `binding` span with a `_delivery_duration_count` sample. The host opens the span in `invoke`, but `time_delivery` skips untimed envelopes, so the counts can differ off rally. The Outcome's "timed as `spindle_command_duration_seconds` times it" also reads against `Record::Decided`, which leaves store time out. The command span has to contain its store spans (R12), so its width is not the sample's.
- I did not confirm that the decider runs on the armed host thread beyond the story's own citation of `decisions.rs:161-176`.

```findings
- file: .engineering/planning/story/request-span-tree.md
  line: 139
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D1 A keeps the staging command's open span in staged_by and has invoke open the binding span from it, but a staged_by entry can outlive the request whose collector it points into (settle_here returns early on invoke(...)?, host.rs:3252-3262, leaving in-flight envelopes and staged_by entries that a later request, tick or seed entry delivers; discard clears them only on Runaway), and the body names no guard: a span handle must carry its arming's identity and a stale or foreign parent must yield no span, with a case that drives the early-return path, else a later request's trace can parent a binding span under another request's span and break R9/R12."
```
