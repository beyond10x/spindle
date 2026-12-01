---
format: aep.planning-md/3
id: review-result:wave58-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 58
relations:
- reviews: story:deployed-queue-gauges
revision: 1
---
approve

**What I read:** 1 story and 4 artifacts around it. I ran `aep plan artifact show` on `epic:runtime-observability-depth`, `story:deployed-queue-gauges` (the store draft, revision 1), `story:queue-families`, `story:component-process-observe`, `story:telemetry-frame-capacity` and `story:periodic-bindings-in-run`. I also ran `aep plan artifact graph`, searched `.engineering/planning/` for the story id and `SPINDLE_TELEMETRY_READS`, and read the cited lines of `cli.rs`, `component.rs` and `deploy.rs` at 51048d146.

**Promises traced: 9 of 9.**

From the epic, for the control process of `deploy`:
- Outbox envelopes and their age, unacknowledged envelopes per binding, and pending ticks per periodic binding (`runtime-observability-depth.md:7`, `:23-24`). The Outcome claims all four, at `deployed-queue-gauges.md:9-13`.
- Labels come from the model and are bounded by it (`:25-27`). D2 A claims this, and its case drops a binding the model does not let the component report.
- `/__spindle/metrics/families` lists the families (`:9-10`, `:28-29`), and every exposed family is listed (acceptance). The Outcome at `:15` and the `the_control_families_match_its_exposition` guard claim these.
- Row 11's dependency, "a telemetry frame that carries a gauge" (`:104`). D1 and D2 claim it.

From the store draft's two open questions, both now answered:
- How a frame carries the gauges so an older control process still reads it: D1.
- Whether this story shares a design with `story:telemetry-frame-capacity`: D5.

**Out of scope, but named in the body:**
- No page: the epic leaves pages out, and the body's Not in this story list says the same.
- Firecracker guests: the body leaves them out by name at `:389`.
- Exited instances (D7): an explicit decision, not a silent narrowing.
- The pending-ticks gauge is reachable in a deployed run, because `story:periodic-bindings-in-run` is implemented and `component.rs:821` starts the periodic bindings.

**Nothing claimed beyond the parent.** The help text changes for `--component` and `play` follow from the change, since both call the same `link` (`component.rs:555`, `:797`). The `queue_reading` setting is test-only. No other artifact claims these gauges.

**What I could not establish:**
- One issue outside my lane, for the design critic: the epic's row 11 (`runtime-observability-depth.md:104`) still lists "a telemetry frame that carries a gauge" as a dependency. Under D5 A that is reversed: `story:telemetry-frame-capacity` now depends on this story. The coordinator may want to update the row when recording the new edge.
- I did not check that the cited code lines say what the body claims. That belongs to the acceptance and design lanes.

```findings
[]
```
