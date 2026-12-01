---
format: aep.planning-md/3
id: review-result:wave58-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 58
relations:
- reviews: story:deployed-queue-gauges
revision: 1
---
approve

**What I read:** one story. I read the revised body at `<local path>` and the stored draft with `aep plan artifact show story:deployed-queue-gauges`. I also read:
- `story:component-process-observe` and `.engineering/planning/story/telemetry-frame-capacity.md`
- the epic's delivery table, `.engineering/planning/epic/runtime-observability-depth.md:92-107`
- the output of `aep plan artifact relations`, `aep plan artifact graph` and `aep plan artifact validate`. The validator says the store is valid; its only warnings are old review-results with no recorded outcome, none of them this set's.

**Edges walked:**
- I walked about 20 edges, outside the set too. These covered the story's 4, the 2 of `story:telemetry-frame-capacity`, 5 each of `story:queue-families` and `story:control-process-metrics`, and the edges into and out of `story:component-process-observe`.
- There is no cycle. The proposed new edge (`story:telemetry-frame-capacity` `depends_on` this story) points one way only. `telemetry-frame-capacity` has no `depends_on` edge of its own, only `serves` and `informed_by`.
- The body gives a reason beside that edge: the later story reuses this story's variable and sizing row, and both edit `frame.rs` and `sender.rs`. So it is a recorded ordering, not an unexplained chain.

**Acceptance reads traced:** 14, checked in the tree at 51048d146. Among them:
- the `rally-table-0` sample fixture
- `a_frame_validates_against_the_sample_schema` (`transport.rs:192`) and the frame size test (`frame.rs:449`)
- `launch_variables` (`process.rs:407`) and `Host::reader` (`host.rs:1874`)
- in `metrics.rs`: `queued` (`:924`), `deployment_exposition` (`:473`), `mod queues` (`:1840`) and `:1803`
- in `control.rs`: `FRAMED_FAMILIES` (`:905`), `state_of` (`:701`), and the cases at `:546`, `:1003` and `:1151`
- the fixture setting `exit_after_ms`
- `CASES` and `a_second_specification_runs_split` in `run_component.rs`

Each one already exists and was made by an implemented story or earlier work. No sibling in the set produces any of them. The two producers the design rests on, `queue-families` and `control-process-metrics`, both have `depends_on` edges.

**Wave 57 overlap:** `story:component-process-observe` (still active) rewrote parts of `component.rs` and `run_component.rs`. But the sender in `link` and `a_second_specification_runs_split` are already on `origin/main`, at `component.rs:524` and `run_component.rs:625`. So nothing in this story depends on how wave 57 behaves, only on line numbers that moved; no edge is needed.

**Shape:** the story is one end-to-end slice: the launcher variable, the instance's reading, the frame field, the control process's exposition, and a case at each layer. It is not cut by layer, and the read variable is not split from the field it guards.

**What I could not establish (all outside my lane):**
- The epic's row 11 (`runtime-observability-depth.md:100`) still lists "a telemetry frame that carries a gauge" as a prerequisite, which this story now delivers itself. That row will be stale once the story lands; it is a scope or coordinator matter.
- `telemetry-frame-capacity.md:52` cites `frame.rs:64` for `deny_unknown_fields`, which is now at `:104`. That stale citation is in that story's body, not this one.
- Whether the control case, which uses the fixture's `queue_reading` stand-in (D8), plus the separate CLI and ingress cases together prove the deployed path is the acceptance critic's question.

```findings
[]
```
