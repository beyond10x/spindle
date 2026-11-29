---
format: aep.planning-md/3
id: story:telemetry-frame-capacity
kind: story
status: draft
title: A telemetry frame leaves out the histograms nothing was observed in
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/processes.rs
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
revision: 5
---
## Outcome

A telemetry frame carries every counter of its catalogue and only the histograms that hold an
observation. A histogram nothing was observed in is left out of the frame, so a frame's size
follows the commands, events and entities that ran, not the whole catalogue. A test builds the
largest frame each component of the rally example can produce and prints its size beside
`FRAME_LIMIT`. A frame still over the limit is dropped and counted, as now.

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

## Decided when planned

- **No change to the wire or its readers.** `spindle.observe.Sample` keeps its fields
  (`ess/domains/observe.yaml:177-209`), and `Frame` stays `deny_unknown_fields` (`frame.rs:64`).
  A frame split over several samples is not taken. The control process keeps each sample whole
  (`crates/spindle-control/src/hub.rs:109`), and the UI drops a sample whose `sequence` is not above
  the last (`ui/src/App.vue:43`), so split parts would be lost or shown partial. Splitting needs a
  new field and a change to every reader, a decision this story does not take.
- **The sender leaves out empty histograms.** `Transmitter::frame` (`sender.rs:145-170`) drops each
  histogram whose `counts` are all 0. `Counters::snapshot` does not change, so `/__spindle/metrics`,
  which reads the snapshot (`crates/spindle-ingress/src/observe/metrics.rs:690`), still writes
  every histogram with its zero buckets.
- **Readers already accept a frame without some histograms:**
  - `FrameReader` reads `histograms` as a list (`frame.rs`, `Frame`).
  - The control process passes the frame on whole as JSON (`crates/spindle-control/src/control.rs:620-636`)
    and reads no histogram by name.
  - The UI draws the histograms the latest sample holds (`ui/src/screens/InstanceScreen.vue:62`).
  - The UI's fixture test checks only that each histogram in a sample is declared
    (`ui/src/api/types.test.ts:84`).
- **Counters stay complete.** The UI shows a declared counter that a sample does not carry as
  "never reported" (`InstanceScreen.vue:25`, `ui/src/lib/summary.ts:17`). Leaving out zero
  counters would change what it shows for a counter at 0.
- One test changes its expectation: `crates/spindle-cli/tests/spindle-cli/processes.rs:569-584`
  expects a frame to carry every catalogued histogram name. It now expects every counter name, and
  histogram names that are a subset of the catalogue and include every histogram that was observed.

## Acceptance

- `an_empty_histogram_is_left_out_of_the_frame`
  (`crates/spindle-telemetry/tests/spindle-telemetry/transport.rs`): a transmitter over a rally
  catalogue with one command recorded sends a frame with every catalogued counter. Its histograms
  are exactly the ones that command's record filled. It fails while `Transmitter::frame` copies
  every histogram.
- `a_lost_frame_loses_no_count` (`transport.rs:76`) compares the third frame's histograms with the
  snapshot's non-empty histograms, and still passes.
- `the_largest_rally_frame_fits_the_limit` (`transport.rs`): for each component of
  `examples/rally/ess`, every counter set to `u64::MAX`, every histogram filled in every bucket,
  and 16 recent answers of `PAYLOAD_LIMIT` bytes. The test prints the component, the frame's bytes
  and `FRAME_LIMIT`, and fails if a frame is over the limit. It reads only the rally
  specification: the repository holds 218 `system.yaml` roots, 216 of them test fixtures, and
  compiling all of them would break the test budget.
- `a_frame_over_the_limit_is_dropped_not_sent` (`transport.rs:113-138`) passes unchanged. Its
  oversized entry is a counter, which is never left out.
- `processes.rs` (`spindle-cli`) passes with the expectation above.
- `FRAME_LIMIT`'s doc (`frame.rs:22-40`), the transport docs (`crates/spindle-telemetry/src/lib.rs:41-52`),
  `docs/design/observe.md:98` and `website/docs/concepts/observe.md:205` say that a frame carries
  only the histograms that hold an observation. `CHANGELOG.md` names it under `### Fixed`.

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
- **Files:** `crates/spindle-cli/tests/spindle-cli/processes.rs:549-584` — cited
- **Files:** `crates/spindle-telemetry/src/lib.rs:41-52` (transport docs) — inferred
- **Read, not edited:** `crates/spindle-telemetry/src/catalogue.rs:166`, `src/counters.rs:175-192`,
  `crates/spindle-control/src/control.rs:620-636`, `crates/spindle-control/src/hub.rs:109`,
  `ui/src/screens/InstanceScreen.vue`, `ui/src/api/types.test.ts:84` — cited
- **Not touched:** `crates/spindle-telemetry/src/port.rs`, `ess/domains/observe.yaml`, the UI — cited
- **Documents:** `docs/design/observe.md:98`, `website/docs/concepts/observe.md:205`, `CHANGELOG.md` — inferred
- **Would collide with:** any unit on `frame.rs`, `sender.rs`, `lib.rs` module docs or
  `transport.rs`; any unit that adds catalogue entries, whose frames the new rally test measures
- **Safety fact:** a frame without some histograms is read whole by every reader in the tree
  (control passes it on as JSON, the UI draws what is present); proof level 2, unproven
