---
format: aep.planning-md/3
id: story:decimal-text-in-dead-letters-and-replay
kind: story
status: archived
title: Dead letters and replay carry a Decimal input as the text of its value
relations:
- serves: vision:spindle
- informed_by: story:command-input-decimal-text
revision: 3
transitions:
- {from: "draft", to: "archived", at: "2026-11-30T04:18:40Z", actor: "human:operator", revision: 3}
---
# Dead letters and replay carry a Decimal input as the text of its value

## Outcome

A command input of type `Decimal` that a dead letter keeps, or that a replay sends again, is carried and shown as the decimal text of its value, as every other write of a Decimal is since `story:command-input-decimal-text`: `"12.50"` sent is `"12.5"`, an integral value carries `.0`.

Today the console's dead letters (`letter`) and replay pass a command's input through as it was sent, so a Decimal sent as `"12.50"` or `12.5` shows and replays in the spelling it arrived in (noted as not done in that story's Delivered section).

## Acceptance

- A dead letter of a command whose Decimal input was sent as `"12.50"` shows `"12.5"`; one sent as the number `100` shows `"100.0"`.
- A replay of that dead letter runs the same command with the same value and answers as the first attempt would have.

## Withdrawn

# story:decimal-text-in-dead-letters-and-replay: its premise does not hold at 49631a56b

Not planned for wave 50. The draft promises that a dead letter "shows" a `Decimal` input as the
text of its value and that a replay answers as the first attempt would. Neither has an observable
gap today:

- Nothing shows a dead letter's input. `GET /api/dead-letters` lists binding, event, command,
  outcome, error, attempts and `unknown`, "never a value of its input"
  (`crates/spindle-ingress/src/console.rs:686-723`); the store keeps the input "for that run alone;
  what lists a dead letter names no value of it" (`crates/spindle-kernel/src/store.rs:256-261`).
  `POST /api/dead-letters/replay` answers component, id, command, result, outcome and the new
  letter's id, no input (`console.rs:725-800`).
- A dead letter is kept only for a command a binding or a periodic binding invoked
  (`store.rs:256-258`); its input is built by the host from an event payload, not sent by a
  client, so no client spelling reaches it.
- A replay runs the kept input through `Host::attempt` (`crates/spindle-host/src/host.rs:1670-1700`)
  into the kernel, which reads every `Decimal` of an input, string or number, as the number that
  text parses to before anything else (`crates/spindle-kernel/src/execute.rs:299-311`,
  `typed::decimals` `crates/spindle-kernel/src/typed.rs:49-66`). The replayed command therefore
  reads the value the first attempt read.
- An escalation publishes an event from the command's input (`host.rs:201-210`); published
  payloads are already written with `Decimal` text since `story:command-input-decimal-text`.

The draft's one claim that still holds: a dead letter keeps the input bytes its binding built
(`store.rs:270-271`), which nothing reads but the replay. Recommendation: withdraw the draft, or
keep it as a test-only pin (a binding's `Decimal` input dead-lettered and replayed answers the
first attempt's outcome) if the coordinator wants the guard; it has no "fails before".
