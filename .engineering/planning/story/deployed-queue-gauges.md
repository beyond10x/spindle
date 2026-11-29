---
format: aep.planning-md/3
id: story:deployed-queue-gauges
kind: story
status: draft
title: The control process of deploy writes its instances' queue gauges
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:queue-families
- depends_on: story:control-process-metrics
revision: 1
---
# The control process of deploy writes its instances' queue gauges

## Outcome

`GET /__spindle/metrics` on the control process of `deploy` writes the queue gauges of
`story:queue-families` (outbox depth and oldest age per component, unacknowledged envelopes per
`at_least_once` binding, pending ticks per periodic binding) for each placed instance, labelled
with `placement` as `story:control-process-metrics` labels the other families.

## Why

`epic:runtime-observability-depth` promises the queue families on the control process of
`deploy`. Wave 45's `story:queue-families` D7 keeps them to a served `run --observe`, because a
telemetry frame carries only catalogue counters and histograms
(`crates/spindle-telemetry/src/frame.rs:105-125`, `deny_unknown_fields`) and a gauge needs a new
field of `spindle.observe.Sample`, which every reader of a frame must accept. What waits builds up
across processes, so a deployed run is where these gauges matter. Filed by the coordinator on
2026-11-29 from wave 45's plan critics (scope, round 1).

## Open

- How a frame carries a gauge so that a control process of an older release still reads it.
- Whether it shares a design with `story:telemetry-frame-capacity`, which also changes the frame.
