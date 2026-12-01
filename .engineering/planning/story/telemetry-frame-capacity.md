---
format: aep.planning-md/3
id: story:telemetry-frame-capacity
kind: story
status: draft
title: A telemetry frame never drops its samples for its size
relations:
- serves: vision:spindle
- informed_by: epic:runtime-observability-depth
- depends_on: story:deployed-queue-gauges
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-telemetry/src/frame.rs
- confidence: inferred
  path: crates/spindle-telemetry/src/lib.rs
- confidence: cited
  path: crates/spindle-telemetry/src/sender.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/transport.rs
- confidence: inferred
  path: docs/design/observe.md
- confidence: inferred
  path: website/docs/concepts/observe.md
revision: 8
---
## Outcome

A component's telemetry frame reaches the collector with every counter and histogram of its
catalogue, whatever the size of that catalogue. A test builds the largest frame each component of
the rally example can produce and prints its size beside `FRAME_LIMIT`. How a frame larger than the
limit is carried is open: see Why.

## Why

Found by wave 39's U4 adversary (`crates/spindle-telemetry/src/frame.rs:38`). Wave 39 gave each
command two histograms, each event one and each entity two in an instance's catalogue. A histogram
costs up to 704 bytes in a frame, against 112 for a counter (`frame.rs` `sizing` `:42-51`), and
`Counters::snapshot` writes every catalogued entry whether or not it ran
(`crates/spindle-telemetry/src/counters.rs:175-192`). A frame over `FRAME_LIMIT` is dropped whole
(`crates/spindle-telemetry/src/sender.rs:180-183`).

The story's first Acceptance named the wrong cause. More commands in one interval do not make a
frame larger: counters are cumulative, and recent answers stop at 16 (`frame.rs:20`). The size
comes from the catalogue. The scoper found this on 2026-11-29.

Rejected when wave 41 was planned (2026-11-29, plan critics round 1): leaving out the histograms
that hold no observation. It shortens a typical frame, but a component whose every histogram holds
an observation still sends its whole catalogue, so the largest frame, the one that is dropped, does
not shrink. The story left wave 41 as a draft. The design is open. A frame split over several
samples needs a new field of `spindle.observe.Sample` (`ess/domains/observe.yaml:177-209`;
`Frame` is `deny_unknown_fields`, `frame.rs:64`) and a change to every reader: the control process
keeps each sample whole (`crates/spindle-control/src/hub.rs:109`), and the UI drops a sample whose
`sequence` is not above the last (`ui/src/App.vue:43`). A limit derived from the catalogue changes
what the collector accepts. Either is a decision taken before this story is planned again.

This story serves `epic:runtime-observability-depth` only as background: the epic's histograms grow
the frame, but the epic promises nothing about frame size, so the edge is `informed_by`.

## Acceptance

- `the_largest_rally_frame_is_measured` (`crates/spindle-telemetry/tests/spindle-telemetry/transport.rs`):
  for each component of `examples/rally/ess`, every counter set to `u64::MAX`, every histogram
  filled in every bucket, and 16 recent answers of `PAYLOAD_LIMIT` bytes. The test prints the
  component, the frame's bytes and `FRAME_LIMIT`. It reads only the rally specification: the
  repository holds 218 `system.yaml` roots, 216 of them test fixtures, and compiling all of them
  would break the test budget.
- A component whose largest frame is over `FRAME_LIMIT` delivers every counter and histogram to the
  collector, and the collector and the UI show the full set. The mechanism is the open decision
  above.
- A single entry over the limit is still dropped and counted
  (`a_frame_over_the_limit_is_dropped_not_sent`, `transport.rs:113-138`).

## Scope

Derived 2026-11-29 by `story-scoper` at 9d9bfe85d. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-telemetry`, the frame and its sender — cited
- **Files:** `crates/spindle-telemetry/src/sender.rs` (`Transmitter::frame` `:145-170`, its doc
  `:114-121`, the drop `:180-183`) — cited
- **Files:** `crates/spindle-telemetry/src/frame.rs:22-60` (`FRAME_LIMIT`, its doc table, `mod
  sizing`, the compile-time assert) and `:408-463` (`the_frame_limit_holds_the_largest_frame_it_was_sized_for`) — cited
- **Files:** `crates/spindle-telemetry/tests/spindle-telemetry/transport.rs` (`rally()` `:18`,
  `a_lost_frame_loses_no_count` `:76`, `a_frame_over_the_limit_is_dropped_not_sent` `:113-138`) — cited
- **Files:** `crates/spindle-telemetry/src/lib.rs:41-52` (transport docs) — inferred
- **Read, not edited:** `crates/spindle-telemetry/src/catalogue.rs:166`, `src/counters.rs:175-192` — cited
- **Also likely, if a split changes the wire:** `ess/domains/observe.yaml:177-209`,
  `crates/spindle-control/src/collect.rs`, `crates/spindle-control/src/hub.rs:109`,
  `ui/src/App.vue:40-45` — inferred
- **Documents:** `docs/design/observe.md:98`, `website/docs/concepts/observe.md:205`, `CHANGELOG.md` — inferred
- **Would collide with:** any unit on `frame.rs`, `sender.rs`, `lib.rs` module docs or
  `transport.rs`; any unit that adds catalogue entries, whose frames the rally test measures
