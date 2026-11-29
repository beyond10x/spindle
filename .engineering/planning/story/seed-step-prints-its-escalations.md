---
format: aep.planning-md/3
id: story:seed-step-prints-its-escalations
kind: story
status: draft
title: A served run's seed step prints its escalations on its own turn
relations:
- serves: vision:spindle
- informed_by: story:periodic-bindings-in-run
revision: 1
---
# A served run's seed step prints its escalations on its own turn

## Outcome

The served loop's seed step (`seeding.step`, `crates/spindle-cli/src/serve.rs`) empties
`take_escalated()` and `take_unkept()` through `serve::not_taken`, as a request turn and, since
wave 46, a tick turn do. Today a seed command's escalation is printed only after the next HTTP
request.

## Why

Found while fixing wave 46's adversary finding 4 on `story:periodic-bindings-in-run`
(pre-existing in the seed step).
