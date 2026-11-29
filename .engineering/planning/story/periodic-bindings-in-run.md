---
format: aep.planning-md/3
id: story:periodic-bindings-in-run
kind: story
status: draft
title: run and run --component fire the periodic bindings they host
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
revision: 1
---
# run and run --component fire the periodic bindings they host

## Outcome

A served `run` and `run --component` start each periodic binding the process hosts on the wall
clock, as `play --component` does for rally today (`crates/spindle-cli/src/component.rs:189-202`).
The host context fields a periodic binding needs (rally's `match_id`,
`examples/rally/ess/components.yaml:64-66`) come from a source both forms read, not from a
rally-only flag. Pending ticks are not persisted (`epic:split-run`, ESS's `lifetime:
host_instance`).

## Why

`run` fires no periodic binding (`crates/spindle-cli/src/cli.rs:669-670`), and wave 45's
`story:run-one-component` D1 keeps `run --component` the same, because the host context fields
come only from `play --match-id`. `story:deploy-launches-any-model` switches `deploy` from
`play --component`, which starts periodic bindings, to `run --component`; without this story that
switch would stop every periodic binding of a deployed run. Filed by the coordinator on
2026-11-29 from wave 45's plan critics (scope, round 1).

## Open

- The source of host context fields: a setting per field (`SPINDLE_SETTING_<FIELD>`), a flag, or
  an environment table. To be decided when the story is planned.
- Whether `spindle_timer_pending_ticks` (`story:queue-families`) is covered by this story's tests.
