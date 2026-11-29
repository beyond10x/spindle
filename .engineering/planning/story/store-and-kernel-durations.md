---
format: aep.planning-md/3
id: story:store-and-kernel-durations
kind: story
status: implemented
title: An observed run times the decision and the store separately
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w39_u4.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/supplied.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/telemetry.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-telemetry/src/catalogue.rs
- confidence: cited
  path: crates/spindle-telemetry/src/counters.rs
- confidence: cited
  path: crates/spindle-telemetry/src/frame.rs
- confidence: cited
  path: crates/spindle-telemetry/src/kernel.rs
- confidence: cited
  path: crates/spindle-telemetry/src/lib.rs
- confidence: cited
  path: crates/spindle-telemetry/src/port.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/blocking.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/adversary_w39_u4.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/main.rs
- confidence: inferred
  path: crates/spindle-telemetry/tests/spindle-telemetry/record.rs
- confidence: inferred
  path: docs/design/observe.md
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: inferred
  path: website/docs/concepts/observe.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 16
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T02:20:35Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T02:20:35Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T04:21:10Z", actor: "human:operator", revision: 16, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
# An observed run times the decision and the store separately

## Outcome

The single command histogram (`spindle_command_duration_seconds`, `metrics.rs:105-111`, measured
around the whole of `Host::execute`, `host.rs:2552-2611`) is joined by one family per level below
it, labelled with the vocabulary of `story:observe-label-vocabulary`:

- command: `spindle_command_decision_duration_seconds`, a histogram of the kernel's decision
  (guards, outcome selection, effects) per command, store time excluded; labels `component`,
  `domain`, `kind="command"`, `name`;
- store: `spindle_store_read_duration_seconds` and `spindle_store_append_duration_seconds`,
  histograms per component and entity, timed in `CountingStore`; labels `component`, `domain`,
  `kind` (`entity`, or `event` for an event append), `name`.

`spindle_command_duration_seconds` stays as it is, so no reader breaks. The store and decision
timings are also emitted as telemetry `Record`s with their start instant, which
`story:request-span-tree` reads. Two parts of the filed story run after this one:
`story:request-histogram-operation-labels` (the request histogram's operation labels) and
`story:admission-durations` (the admission gauge).

## Acceptance

- `store_reads_and_appends_are_timed` (spindle-host, `tests/spindle-host/telemetry.rs`): after a
  scripted sequence on the rally example, the store read and append histograms' `_count` per
  entity equal the loads, scans and landed writes the sequence made.
- `the_decision_excludes_the_store` (spindle-host, `tests/spindle-host/supplied.rs`): a supplied
  store sleeps 50 ms on each of exactly 2 appends made by one named command; after that command
  the store append histogram's `_sum` is at least 100 ms, and the decision histogram's `_sum` for
  the command is below the store append histogram's `_sum`; the test runs under 1 s.
- `record::a_store_call_is_recorded_with_its_start` (spindle-telemetry): a store call through
  `CountingStore` records a `Record::Stored` with its entity, its operation, a start instant and an
  elapsed time.
- `record::a_command_decision_is_recorded_with_its_start` (spindle-telemetry or spindle-host): an
  executed command records a `Record::Decided` with its command, a start instant and an elapsed
  time that excludes the store time of the call.
- `observe::the_families_route_lists_what_the_metrics_expose` passes unchanged with the three new
  families in `FAMILIES`, and `metrics::tests::the_families_are_the_specified_families` holds them
  equal to `ess/fixtures/observe/metrics/families.json`.
- `observe::every_counted_catalogue_counter_is_exposed` and the catalogue test
  (`tests/spindle-telemetry/catalogue.rs:113-135`) cover each new `Key`.
- `metrics::tests::an_aggregated_scrape_drops_the_specified_labels`: an aggregated scrape writes
  `domain` and `name` empty on the three new families.
- `spindle_command_duration_seconds` keeps its entry in `families.json` unchanged (name, kind,
  level, unit, the `command` label), held by `metrics::tests::the_families_are_the_specified_families`.
  `the_exposition_is_written_byte_for_byte_as_before` (`metrics.rs:1004`) passes unchanged: it holds
  the writer equal to its reference over a fixed list of samples, which the new families do not
  enter.
- `website/docs/concepts/observe.md`'s family table lists the three new families with their level
  and labels.
- `docs/design/observe.md` names the new families' catalogue entries (their dotted names).
- `README.md` names the store and decision duration families in its observe paragraph.
- `CHANGELOG.md` `[Unreleased]` `### Added` has one bullet naming the three families.

## Scope

Derived 2026-11-29 by `story-scoper` at 9e4fdd80f; narrowed the same day to the store and decision
timing (the request histogram's labels moved to `story:request-histogram-operation-labels`, the
admission gauge to `story:admission-durations`). Every line is **cited** (read from the story or the
tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-telemetry`: `CountingStore` `src/kernel.rs:56-177` (the
  store calls to time are `load`/`scan` `:80-86` and `commit`/`commit_all`/`remove`/`commit_events`
  `:95-145`); `Record` `src/port.rs:18-63`; the exhaustive `match record` in `Counters::record`
  `src/counters.rs:256-310`; `Key` and `describe` `src/catalogue.rs:59-114,262-310` — cited
- **Primary surface:** `crates/spindle-host/src/host.rs` `Host::execute` `:2552-2611` (`started`
  `:2573`, `sink.executed` `:2611`, around `execute_reaching` `:2590`) — cited
- **Model:** no change; `MetricLevel` (`ess/domains/observe.yaml:556-567`) has `command` and
  `store`, `MetricUnit` has `seconds`, `MetricLabel` has `domain`, `component`, `kind`, `name`,
  `MetricLabelKind` has `entity`, `command`, `event` — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs`: `FAMILIES` `:62` gains the new
  families; `SPECIFIED_LABELS` `:288-296` gains `domain` and `name`; `counted` `:653-703` gains arms
  for the new `Key`s; the module doc `:15-17` is corrected — cited
- **Files:** `ess/fixtures/observe/metrics/families.json` (18 families) gains the new ones — cited
- **Not touched:** `crates/spindle-kernel/src/execute.rs`; every read during the decision goes
  through the `Store` trait, which `CountingStore` wraps (`:363`, `:1008`, `:1015`, `:1078`, `:1160`;
  the commit at `:2010-2020`) — cited
- **Not touched:** `crates/spindle-ingress/src/observe.rs` and the tests that pin the request
  histogram's labels (`story:request-histogram-operation-labels`); `crates/spindle-host/src/admission.rs`,
  `host/reader.rs`, `ess/domains/observe.yaml` and the generated observe files
  (`story:admission-durations`) — cited
- **Tests forced by exhaustive matches:** `crates/spindle-cli/tests/spindle-cli/observe.rs:1173-1240`
  (`every_counted_catalogue_counter_is_exposed`) and
  `crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs:113-135` (histogram if and only if
  the name ends `.duration_us`; source by name prefix) — cited
- **Tests (new):** `crates/spindle-host/tests/spindle-host/telemetry.rs`,
  `crates/spindle-host/tests/spindle-host/supplied.rs` (a supplied store through `Host::supplied`,
  `:117`), `crates/spindle-telemetry/tests/spindle-telemetry/record.rs` — inferred
- **Documents:** `website/docs/concepts/observe.md:56-67` (family table), `docs/design/observe.md:57-60`
  and `:288-291`, `README.md:143`, `CHANGELOG.md` `[Unreleased]` — inferred
- **Would collide with:** `spindle-telemetry` `port.rs`, `counters.rs`, `catalogue.rs`, `kernel.rs`;
  `host.rs` `execute`; `metrics.rs` `FAMILIES`, `SPECIFIED_LABELS`, `counted`; `families.json`;
  spindle-cli `tests/spindle-cli/observe.rs`; `website/docs/concepts/observe.md`; `CHANGELOG.md`
- **Safety fact:** adding histogram entries to the catalogue shifts no counter value, because every
  reader that pairs catalogue entries with snapshot values by position separates them by kind
  first (`topology.rs:82-87` filters `Kind::Counter`; `metrics.rs:653-669` keeps one iterator per
  kind; `ui/src/screens/InstanceScreen.vue:12` keeps `kind === 'counter'`); `Record` is not on any
  wire, frames carry `HistogramValue` (`frame.rs:10,76`) — unproven

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29, revised after
the plan critics' round 1 where noted.

- D1 bucket bounds: every new histogram uses the existing `DURATION_BOUNDS_US`, 10 µs to 1 s
  (`counters.rs:15-17`).
- D2 labels: vocabulary labels only, as in the Outcome; `domain` and `name` join
  `SPECIFIED_LABELS`. An append is one sample per write the call lands, `commit_all` dividing the
  call's time by its writes; a read is `load` and `scan` only (`counts` at open and the event and
  dead-letter reads are not timed).
- D3 hooks: `CountingStore` times each store call and records `Record::Stored { entity, op,
  started, elapsed }`; `Counters` keeps a per-component total of store time; `Host::execute`
  records `Record::Decided { command, started, elapsed }`, its elapsed time minus the store time
  the held component and the components it routed to gained during the call. The kernel is not
  touched and `Record::Command` is unchanged.
- D4 overhead: always timed (two `Instant::now()` calls and one lock-free lookup per store call).
  Revised: no before-and-after timing report is a deliverable.
- D6 only `Record::Stored` and `Record::Decided` carry `started: Instant`.
- Split (revised): the request histogram's labels are `story:request-histogram-operation-labels`,
  and the admission gauge with its D3 admission and D5 decisions is `story:admission-durations`;
  both run after this story, and all three edit `metrics.rs` `FAMILIES` and `families.json`.

## Shared files

`story:view-read-families` also edits `crates/spindle-host/src/host.rs`,
`crates/spindle-telemetry/src/catalogue.rs`, `metrics.rs` and `families.json`; it runs after this
story. `story:binding-external-timer-durations` also edits `catalogue.rs`, `metrics.rs` and
`families.json`; it runs after this story. `story:request-histogram-operation-labels` and
`story:admission-durations` edit `metrics.rs` and `families.json`; they run after this story.

## Delivered

Wave 39, unit U4, merged into wave/39 at e81283a44 (unit 77a86c55c, round 2 690f4dc4f, round 3 a2fe5adac merged at e581cd5d4, adversary 9608836f3). Adversary round 1 found two red cases, a blocker and a warning; round 2 fixed both and one of the two notes.

Changed from the plan, during the wave:

- `Record::StoreTime` carries the time of a store call that adds no histogram sample: a write the store refuses, a write of nothing, a count during a command (`Store::counts`), and a store call outside the component's catalogue (a reset scanning every entity). The decision leaves that time out, and none of it counts as uncatalogued.
- Outside the planned files: the `cli.rs` help line and `website/docs/reference/cli.md`, the family count in `adversary_w35_u2.rs` (18 to 21), the frame doc in `frame.rs` and the README's family list follow from the new families.
- Left for a backlog draft: the new histograms cut a telemetry frame's capacity to about a third of the commands, and a frame over the limit is dropped whole (`frame.rs:38`).
- Round 3: the wave gate's wasm lane failed on the round 2 merge, because spindle-telemetry called `std::time::Instant::now`, which has no clock on wasm32-unknown-unknown. spindle-telemetry now names its `Instant` as spindle-timer does (std natively, web-time on wasm32).
