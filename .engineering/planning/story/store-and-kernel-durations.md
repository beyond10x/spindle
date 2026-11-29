---
format: aep.planning-md/3
id: story:store-and-kernel-durations
kind: story
status: draft
title: An observed run times the decision, the store and admission separately
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: README.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-host/src/admission.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: inferred
  path: crates/spindle-host/src/host/reader.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/supplied.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/telemetry.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: inferred
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-telemetry/src/catalogue.rs
- confidence: cited
  path: crates/spindle-telemetry/src/counters.rs
- confidence: cited
  path: crates/spindle-telemetry/src/kernel.rs
- confidence: cited
  path: crates/spindle-telemetry/src/port.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs
- confidence: inferred
  path: crates/spindle-telemetry/tests/spindle-telemetry/record.rs
- confidence: inferred
  path: docs/design/observe.md
- confidence: inferred
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: inferred
  path: ess/generated/jsonschema
- confidence: inferred
  path: ui/src/api/generated
- confidence: inferred
  path: website/docs/concepts/observe.md
revision: 8
---
# An observed run times the decision, the store and admission separately

## Outcome

The single command histogram (`spindle_command_duration_seconds`, `metrics.rs:105-111`, measured
around the whole of `Host::execute`, `host.rs:2552-2611`) is joined by one family per level below
it, labelled with the vocabulary of `story:observe-label-vocabulary`:

- command: `spindle_command_decision_duration_seconds`, a histogram of the kernel's decision
  (guards, outcome selection, effects) per command, store time excluded; labels `component`,
  `domain`, `kind="command"`, `name`;
- store: `spindle_store_read_duration_seconds` and `spindle_store_append_duration_seconds`,
  histograms per component and entity, timed in `CountingStore`; labels `component`, `domain`,
  `kind` (`entity`, or `event` for an event append), `name`;
- admission: `spindle_admission_duration_seconds`, a gauge per component, how long its admission
  took at start; label `component`.

`spindle_command_duration_seconds` stays as it is, so no reader breaks. The store and decision
timings are also emitted as telemetry `Record`s with their start instant, which
`story:request-span-tree` reads. The request histogram's operation labels are
`story:request-histogram-operation-labels`, after this story.

## Acceptance

- `store_reads_and_appends_are_timed` (spindle-host, `tests/spindle-host/telemetry.rs`): after a
  scripted sequence on the rally example, the store read and append histograms' `_count` per
  entity equal the loads, scans and landed writes the sequence made.
- `the_decision_excludes_the_store` (spindle-host, `tests/spindle-host/supplied.rs`): with a
  supplied store that sleeps 50 ms per append and a command that makes few appends, the decision
  histogram's `_sum` stays below the sleep while the append histogram's `_sum` grows by at least
  it; the test runs under 1 s.
- `admission_is_timed_once_per_component` (spindle-cli `observe.rs`, `RALLY`): two scrapes give the
  admission gauge one sample per component, and the second equals the first.
- `record::a_store_call_is_recorded_with_its_start` (spindle-telemetry): a store call through
  `CountingStore` records a `Record::Stored` with its entity, its operation, a start instant and an
  elapsed time.
- `observe::the_families_route_lists_what_the_metrics_expose` passes unchanged with the four new
  families in `FAMILIES`, and `metrics::tests::the_families_are_the_specified_families` holds them
  equal to `ess/fixtures/observe/metrics/families.json`.
- `observe::every_counted_catalogue_counter_is_exposed` and the catalogue test
  (`tests/spindle-telemetry/catalogue.rs:113-135`) cover each new `Key`.
- `metrics::tests::an_aggregated_scrape_drops_the_specified_labels`: an aggregated scrape writes
  `domain` and `name` empty on the new families.
- `spindle_command_duration_seconds` keeps its name, its `command` label and its bucket bounds in
  `the_exposition_is_written_byte_for_byte_as_before` (`metrics.rs:848`).
- The `MetricLevel` summary of `admission` in `ess/domains/observe.yaml` includes component
  admission at start, and `check:the_generated_types_have_no_drift` passes after
  `task generate:observe`.
- The unit reports the time of one rally command sequence before and after the change, measured
  without the pool, with the number of `Instant::now()` calls added per command.

## Scope

Derived 2026-11-29 by `story-scoper` at 9e4fdd80f; narrowed the same day to the store, decision and
admission timing (the request histogram's labels moved to
`story:request-histogram-operation-labels`). Every line is **cited** (read from the story or the
tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-telemetry`: `CountingStore` `src/kernel.rs:56-177` (the
  store calls to time are `load`/`scan` `:80-86` and `commit`/`commit_all`/`remove`/`commit_events`
  `:95-145`); `Record` `src/port.rs:18-63`; the exhaustive `match record` in `Counters::record`
  `src/counters.rs:256-310`; `Key` and `describe` `src/catalogue.rs:59-114,262-310` — cited
- **Primary surface:** `crates/spindle-host/src/host.rs` `Host::execute` `:2552-2611` (`started`
  `:2573`, `sink.executed` `:2611`, around `execute_reaching` `:2590`) — cited
- **Model:** no new type; `MetricLevel` (`ess/domains/observe.yaml:556-567`) has `admission`,
  `command`, `store`; `MetricUnit` `:569-576` has `seconds`; `MetricLabel` `:578-596` has `domain`,
  `component`, `kind`, `name`; `MetricLabelKind` `:598-605` has `entity`, `command`, `event`. The
  `admission` summary (`:560-561`, "what the ingress decides before the model runs") is reworded
  (D5) — cited
- **Generated (`task generate:observe`, `Taskfile.yml:312-317`):** `ess/generated/jsonschema`,
  `crates/spindle-observe-api`, `ui/src/api/generated` — inferred
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs`: `FAMILIES` `:62` gains the new
  families; `SPECIFIED_LABELS` `:288-296` gains `domain` and `name`; `counted` `:653-703` gains arms
  for the new `Key`s; `exposition` `:540` writes the admission gauge; the module doc `:15-17` is
  corrected — cited
- **Files:** `ess/fixtures/observe/metrics/families.json` (18 families) gains the new ones — cited
- **Files:** `crates/spindle-host/src/admission.rs` `admit` `:56-80` (one iteration per component);
  `Host::with_stores` `host.rs:1152` (the path `run --observe` takes,
  `crates/spindle-cli/src/serve.rs:557`) — cited
- **Also likely:** `crates/spindle-host/src/host/reader.rs:110-120` exposes the admission durations
  beside `placements` and `counters` — inferred
- **Not touched:** `crates/spindle-kernel/src/execute.rs`; every read during the decision goes
  through the `Store` trait, which `CountingStore` wraps (`:363`, `:1008`, `:1015`, `:1078`, `:1160`;
  the commit at `:2010-2020`) — cited
- **Not touched:** `crates/spindle-ingress/src/observe.rs` and the tests that pin the request
  histogram's labels (`tests/spindle-ingress/observe.rs:457`,
  `crates/spindle-cli/tests/spindle-cli/adversary_prometheus.rs:238`); they belong to
  `story:request-histogram-operation-labels` — cited
- **Tests forced by exhaustive matches:** `crates/spindle-cli/tests/spindle-cli/observe.rs:1173-1240`
  (`every_counted_catalogue_counter_is_exposed`) and
  `crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs:113-135` (histogram if and only if
  the name ends `.duration_us`; source by name prefix) — cited
- **Tests (new):** `crates/spindle-host/tests/spindle-host/telemetry.rs`,
  `crates/spindle-host/tests/spindle-host/supplied.rs` (a supplied store through `Host::supplied`,
  `:117`) — inferred
- **Documents:** `website/docs/concepts/observe.md:56-67` (family table), `docs/design/observe.md:57-60`
  and `:288-291`, `README.md:143`, `CHANGELOG.md` `[Unreleased]` — inferred
- **Would collide with:** `spindle-telemetry` `port.rs`, `counters.rs`, `catalogue.rs`, `kernel.rs`;
  `host.rs` `execute` and `admission.rs`; `metrics.rs` `FAMILIES`, `SPECIFIED_LABELS`, `counted`;
  `families.json`; spindle-cli `tests/spindle-cli/observe.rs`; `website/docs/concepts/observe.md`;
  `CHANGELOG.md`; `ess/domains/observe.yaml` and every generated observe file
- **Safety fact:** adding histogram entries to the catalogue shifts no counter value, because every
  reader that pairs catalogue entries with snapshot values by position separates them by kind
  first (`topology.rs:82-87` filters `Kind::Counter`; `metrics.rs:653-669` keeps one iterator per
  kind; `ui/src/screens/InstanceScreen.vue:12` keeps `kind === 'counter'`); `Record` is not on any
  wire, frames carry `HistogramValue` (`frame.rs:10,76`) — unproven

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29.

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
  touched and `Record::Command` is unchanged. Admission: a sibling `admit_timed` in `admission.rs`
  returns the placements and a duration per component; `admit` keeps its signature; the host keeps
  the durations and `Reader` exposes them; `Host::admitted` has none.
- D4 overhead: always timed (two `Instant::now()` calls and one lock-free lookup per store call);
  the unit measures the per-command cost and reports it.
- D5 the admission gauge is at level `admission`, and the `MetricLevel` summary is reworded to
  include component admission at start; the observe types are regenerated.
- D6 only `Record::Stored` and `Record::Decided` carry `started: Instant`.
- Split: the request histogram's `domain`, `kind` and `name` labels are
  `story:request-histogram-operation-labels`, which runs after this story; both edit `metrics.rs`
  `FAMILIES` and `families.json`.

## Shared files

`story:view-read-families` also edits `crates/spindle-host/src/host.rs`,
`crates/spindle-telemetry/src/catalogue.rs`, `metrics.rs` and `families.json`; it runs after this
story. `story:binding-external-timer-durations` also edits `catalogue.rs`, `metrics.rs` and
`families.json`; it runs after this story. `story:request-histogram-operation-labels` edits
`metrics.rs` and `families.json`; it runs after this story.
