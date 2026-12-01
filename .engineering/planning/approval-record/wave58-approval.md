---
format: aep.planning-md/3
id: approval-record:wave58-approval
kind: approval-record
status: accepted
title: 'Wave 58: the control process of deploy writes its instances'' queue gauges'
relations:
- decides: story:deployed-queue-gauges
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T17:30:24Z", actor: "human:operator", revision: 2}
---
Wave 58 takes `story:deployed-queue-gauges` (U1), order 11 of `epic:runtime-observability-depth`, whose dependencies `story:queue-families` and `story:control-process-metrics` are implemented. The coordinator approved it on 2026-12-01 under the owner's standing order that spindle keeps moving with its planned features.

Plan review: the body was refreshed against 51048d146 (wave 57 integrated) and judged by four critics. Round 1: design, scope and parallel safety approved; acceptance asked for a case in which the control process writes a binding or timer gauge line through the same derivation `Control::start` uses. Round 2: acceptance approved.

Decisions taken with the plan, each the plan's default: the gauges travel in an optional field of `spindle-telemetry/1` that an instance sends only when its launcher sets `SPINDLE_TELEMETRY_READS` to name `queues`, so a control process of an older release reads the frames it read before (D1 A); a typed reading per instance, labelled by the control process from its own model through `spindle_ingress::reportable_queues` (D2 A); an entry is listed from its first non-zero frame on (D3 A); ages and pending ticks are read on the instance's clock when the frame is taken (D4 A); `story:telemetry-frame-capacity` stays a story of its own that depends on this one (D5 A); `GET /api/stream` is unchanged (D6 A); only running instances show gauges (D7 A); the control's fixture instance gets a `queue_reading` setting for a deterministic gauge (D8 A).
