---
format: aep.planning-md/3
id: review-result:wave57-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
needs-revision

story:component-process-observe — D6 A builds "the component's surface" in `admit` and gives its recorder to `deciding`, while D2 A gives the `--observe-listen` listener a separate `Surface::new(ir, &[], None)`. The body never says that `admit` builds that observe-only surface for a component with no ingress. So the decider and the listener can each end up with their own recorder, which is the shared-recorder problem D1 B rejects, and on an in-process-only component `spindle_external_causes_total` and the `asks` edges would stay empty, against the Outcome at :22-25 — .engineering/planning/story/component-process-observe.md:166, .engineering/planning/story/component-process-observe.md:209-211, crates/spindle-cli/src/component.rs:731-740, crates/spindle-ingress/src/observe.rs:1465-1478
story:trace-crosses-processes — its acceptance needs a player process to answer `/__spindle/traces/{trace_id}`. Rally's players are `reached_by: in_process` (examples/rally/ess/components.yaml:32, :46), so the only HTTP listener they will have is the `--observe-listen` listener this story adds (D2 A). This body says that story "follows this story", but no `depends_on` edge runs from story:trace-crosses-processes to story:component-process-observe — .engineering/planning/story/trace-crosses-processes.md:44, .engineering/planning/story/component-process-observe.md:439-440, `aep plan artifact graph`

**What I read:**
- Artifacts: the body under review; the stored draft (revision 3); epic:runtime-observability-depth; 13 related stories (front-ingress, cross-component-view-refused, metric-families-route, run-one-component, live-topology, binding-external-timer-durations, control-process-metrics, trace-crosses-processes, kubernetes-scrape-marks, store-and-kernel-durations, view-read-families, queue-families, observe-label-vocabulary, request-span-tree).
- Commands: `aep plan artifact relations`, `graph` and `validate`.
- Code read at 6d220ff56: `component.rs`, `observe.rs`, `surface.rs`, `serve.rs`, `decisions.rs`, `topology.rs`, `reader.rs`, `split_causes.rs`, the notes and rally component files.
- Edges: I walked 6 edges into and out of this story, then the depends_on edges of the 5 stories it depends on and of trace-crosses-processes, which takes the walk outside the set. No cycle.
- Acceptance reads traced to a producer: 5. These are the split-view fixture and `split_view.rs` (made by cross-component-view-refused, an edge proposed in the body), `families.json` (metric-families-route, edge), `rally_split_matches_one_process` (run-one-component, edge), the external-cause families (binding-external-timer-durations, implemented, outside the set) and the notes fixture (already exists). In reverse, one sibling's acceptance reads what this story produces: trace-crosses-processes, with no edge (finding 2).
- `validate` reports nothing for either story.

**What I could not establish:**
- Out of my lane (acceptance): `a_component_counts_its_external_answers` expects `outcome="approved"` with `--answer-default`. But the delivered `run_component_answers_by_default` shows `--answer-default` answering `not-approved` (crates/spindle-cli/tests/spindle-cli/split_causes.rs:377-389). No case covers external causes on a component without an ingress.
- The edges to story:front-ingress and story:cross-component-view-refused are in the body (:41-43) but not yet in the store. The caller records them.
- Whether D4 (the topology filter in spindle-ingress) should be its own story: it can be shown working alone, but it serves the same outcome, so I don't count it as two things in one.

```findings
[{"file": ".engineering/planning/story/component-process-observe.md", "line": 209, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "D6 A builds 'the component's surface' in admit and hands its recorder to deciding while D2 A gives the --observe-listen listener a separate Surface::new(ir, &[], None), and the body does not say admit builds that observe-only surface for a component with no ingress, so the decider and the listener can hold two recorders and an in-process-only component's external-cause families and asks edges stay empty"}, {"file": ".engineering/planning/story/trace-crosses-processes.md", "line": 44, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "its acceptance has an in-process-only rally player process answer /__spindle/traces, which only the --observe-listen listener of story:component-process-observe (D2 A) gives such a process, and no depends_on edge runs from story:trace-crosses-processes to story:component-process-observe"}]
```
