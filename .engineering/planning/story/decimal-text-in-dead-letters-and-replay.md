---
format: aep.planning-md/3
id: story:decimal-text-in-dead-letters-and-replay
kind: story
status: draft
title: Dead letters and replay carry a Decimal input as the text of its value
relations:
- serves: vision:spindle
- informed_by: story:command-input-decimal-text
revision: 1
---
# Dead letters and replay carry a Decimal input as the text of its value

## Outcome

A command input of type `Decimal` that a dead letter keeps, or that a replay sends again, is carried and shown as the decimal text of its value, as every other write of a Decimal is since `story:command-input-decimal-text`: `"12.50"` sent is `"12.5"`, an integral value carries `.0`.

Today the console's dead letters (`letter`) and replay pass a command's input through as it was sent, so a Decimal sent as `"12.50"` or `12.5` shows and replays in the spelling it arrived in (noted as not done in that story's Delivered section).

## Acceptance

- A dead letter of a command whose Decimal input was sent as `"12.50"` shows `"12.5"`; one sent as the number `100` shows `"100.0"`.
- A replay of that dead letter runs the same command with the same value and answers as the first attempt would have.
