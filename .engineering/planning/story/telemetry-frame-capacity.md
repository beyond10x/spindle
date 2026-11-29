---
format: aep.planning-md/3
id: story:telemetry-frame-capacity
kind: story
status: draft
title: A telemetry frame never drops its samples for its size
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

A telemetry frame holds the samples of every command a specification can run in one frame
interval, or splits them over frames, and never drops a whole frame for its size.

## Why

Found by wave 39's U4 adversary (`crates/spindle-telemetry/src/frame.rs:38`): wave 39 gave each
command two histograms, each event one and each entity two in the instance's catalogue, so a frame
holds about a third as many commands as before, and a frame over the limit is dropped whole. No
specification in the repository reaches the limit today.

## Acceptance

- A run with more commands in one interval than one frame holds delivers every sample, split over
  frames, with no frame dropped.
- A test names the largest frame the repository's specifications produce and the limit.
