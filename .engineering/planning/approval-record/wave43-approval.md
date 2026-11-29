---
format: aep.planning-md/3
id: approval-record:wave43-approval
kind: approval-record
status: accepted
title: Wave 43 serves the control process's metrics
relations:
- decides: story:control-process-metrics
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T09:46:00Z", actor: "human:operator", revision: 2}
---
Wave 43 is approved with one story, `story:control-process-metrics`: the control process of
`deploy` serves `GET /__spindle/metrics` and `GET /__spindle/metrics/families` from its instances'
frames, each series labelled with the placed instance.

Approved by the operator under the standing rule that wave scope from accepted epics with budget
fixes first is the coordinator's to decide. No other story qualified: every candidate is draft,
none is a budget fix, and those near this code (`story:queue-families`,
`story:telemetry-binding-per-vm-instance`) touch the same files.

Plan critics, round 1: design approve; acceptance (3 warnings), parallel safety (1 warning) and
scope (1 warning) asked for revisions, all fixed in the story body and the wave page without a
second round. No blocker.

Release 0.37.0 follows the wave.
