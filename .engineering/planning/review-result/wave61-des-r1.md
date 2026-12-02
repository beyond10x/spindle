---
format: aep.planning-md/3
id: review-result:wave61-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 61
relations:
- reviews: story:otlp-trace-export
revision: 1
---
approve

No blocker. The set is the single story `story:otlp-trace-export`, plus the draft `story:trace-crosses-processes` read only as its consumer. Two notes below, neither of which blocks approval.

**Graph.**
- I walked 5 edges of this story and its consumer, outside the set as well: `story:otlp-trace-export` has `serves`, `decomposes` and `depends_on story:request-span-tree`, and `story:structured-json-logs` has `informed_by` pointing to it.
- I also followed `story:request-span-tree` to its five `depends_on` edges, including `story:trace-nouns-specified`, and the consumer's three.
- I found no cycle and no serialising chain.
- `aep plan artifact validate` reports `valid`; the review-result warnings it lists are not findings.

**Acceptance reads.** I traced 5 reads to a producer.
- The trace route and the `request_spans.rs` module are produced by `story:request-span-tree`, and an edge records that.
- `ess/fixtures/observe/traces/rally-open-match.json` is produced by `story:trace-nouns-specified`. No direct edge records it, but `story:request-span-tree` depends on it and that story is delivered. This is fine.
- The `egress::Webhook` receiver pattern, `Call::post` and `calls.rs` all exist at 9a5d8cf6.
- Result: 3 reads trace to producers in the extended set, all recorded or transitively recorded. Zero hidden dependencies.

**Shape.**
- The story is vertical: one configuration table, one hand-off, one mapping and thread, one metric family, one stub-collector test module. It can be shown working end to end alone.
- The `spindle-ingress` / `spindle-cli` split (D7) puts the hand-off and counts on one side and the mapping and transport on the other. Both halves are tested through the same served cases. I did not find a half-abstraction.
- Facts I checked in the tree:
  - `FAMILIES` has 32 entries.
  - `Ring.traces` is `BTreeMap<String, Value>` today, so the `Arc` change in the Scope is real.
  - `Call::post` takes `&Runtime`, and `Call` has `name` as a field with no accessor.
  - Serve step 2 of the run's end order matches `serve.rs:933-948`.

**Out of my lane.**
- Whether the stalled-receiver bound `dropped >= 1` is sound is acceptance's.
- Whether the shared files (`main.rs`, `serve.rs`, `observe.yaml`) are safe against the listed drafts is parallel safety's.

```findings
[
  {"file": ".engineering/planning/story/otlp-trace-export.md", "line": 476, "category": "design", "severity": "note", "verdict": "approve", "origin": "introduced", "message": "Seam with the consumer: story:trace-crosses-processes has no depends_on edge to this story (graph: its edges run to request-span-tree, run-one-component and component-process-observe). Its outcome leaves joining the process-local traces to the OTLP collector, so it needs this exporter. The wiring that would make a component process export, which this story leaves out at line 487-488, is also not in that story's scope: its scope lists no cli.rs, main.rs, serve.rs or otlp.rs. Close it in the consumer's own critics with depends_on story:otlp-trace-export and a scope line for starting the exporter under run --component."},
  {"file": ".engineering/planning/story/otlp-trace-export.md", "line": 201, "category": "design", "severity": "note", "verdict": "approve", "origin": "introduced", "message": "D3 (line 179-180) keys the root on the absence of parent_span_id, and D4 puts spindle.dropped_spans on 'the root span'. In a component process of a split run, the first span of a trace will carry a remote parent, so 'root' has two readings. Say the mapping keys dropped_spans on the first span of the trace (as the trace-nouns form states), so the consumer does not have to reopen D4."}
]
```
