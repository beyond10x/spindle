---
format: aep.planning-md/3
id: review-result:wave61-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 61
relations:
- reviews: story:otlp-trace-export
revision: 1
---
needs-revision

- `story:otlp-trace-export` — "Not in this story" hands export from `run --component` to `story:trace-crosses-processes` ("`story:trace-crosses-processes` lifts `--component`'s refusal of `--observe-traces`"), and D3 and "Would collide with" say a component process "then exports with the same mapping". That story's body claims neither the lifted refusal nor any export. Its outcome ends "joining them is the reader's work (the OTLP collector, or the console)", which needs each component process to export. Neither story's outcome claims this, so the export half of the epic's "export over OTLP, and a trace that follows an event from one component process to another" has no owner. The fix is for this story to say that no story claims component-process export yet and that it goes to the later story's own critics, or that `story:trace-crosses-processes` is to be revised. — .engineering/planning/story/otlp-trace-export.md:487 (also :176-177, :476-477); the unclaimed promise is quoted at `.engineering/planning/story/trace-crosses-processes.md:41`; epic promise at `.engineering/planning/epic/runtime-observability-depth.md:35`

**What you read:** 3 artifacts. I read the epic whole (`aep plan artifact show epic:runtime-observability-depth`), the new body at `w61/plan/otlp-trace-export.md`, `story:trace-crosses-processes` and the store's older draft of this story. I also ran `aep plan artifact graph` and grepped `component-process-observe`, `trace-crosses-processes` and the epic for export, OTLP and the `--component` refusal. I extracted 8 promises from the epic (the six outcome bullets, the OTLP half of the traces bullet, and the traces acceptance line). I traced all 8 to an item. The OTLP export promise is claimed by this story for a served `run`, and its component-process half is the finding above. The tracing set (nouns, span tree, crosses-processes) covers the rest.

**What I checked and did not raise:**
- The new family `spindle_trace_exports_total` and the `[observe]` table are traceable to the export promise, because the story's own outcome says exported, failed and dropped traces are counted, so I did not call them reach.
- The epic's exclusions (no collector deployment, no persistence of traces across a restart, no front ingress, no dashboard) are not touched.
- The old acceptance tag is answered by D58 A, as the body says.

**What I could not establish:** nothing. Acceptability of the cases, design soundness and wave collisions are out of my lane and did not set the verdict.

```findings
[{"file": ".engineering/planning/story/otlp-trace-export.md", "line": 487, "category": "scope", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "Export from run --component is handed to story:trace-crosses-processes as lifting the refusal of --observe-traces and exporting with the same mapping (also :176-177, :476-477), but that story's body claims neither the lifted refusal nor any export; it says only that the OTLP collector joins the processes' spans (trace-crosses-processes.md:41). The epic promise 'export over OTLP, and a trace that follows an event from one component process to another' (runtime-observability-depth.md:35) therefore has no owner for component-process export; this story must say so or the receiving story must claim it."}]
```
