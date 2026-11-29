---
format: aep.planning-md/3
id: story:refused-ticks-in-dead-letters
kind: story
status: draft
title: A refused periodic tick does not fill the dead-letter store
relations:
- serves: vision:spindle
- informed_by: story:periodic-bindings-in-run
revision: 1
---
# A refused periodic tick does not fill the dead-letter store

## Outcome

Decide and implement what a refused periodic tick leaves behind. Today `Host::attempt` keeps every
refused command as a dead letter, a tick included (`crates/spindle-host/src/host.rs`,
`website/docs/concepts/components-and-bindings.md`: "A command a periodic binding invoked is kept
the same way, without an event"; spindle-host's `adv_w31_u8_a_refused_tick_is_kept_without_an_event_and_replayed_as_a_tick`).
Since wave 46 a served `run` ticks on the wall clock: a rally run with
`SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID` set and no match opened adds one `no-such-match` dead
letter a second, on a durable store too, and `GET /api/dead-letters` fills with them.

## Why

Found by wave 46's adversary on `story:periodic-bindings-in-run` (finding 3). The next period is a
tick's retry; whether a dead letter for it carries anything a replay needs is open.
