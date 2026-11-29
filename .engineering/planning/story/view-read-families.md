---
format: aep.planning-md/3
id: story:view-read-families
kind: story
status: implemented
title: An observed run counts and times every view read, with the rows it returned
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
- depends_on: story:store-and-kernel-durations
- depends_on: story:view-paging
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: README.md
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w42_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/play.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/reader.rs
- confidence: cited
  path: crates/spindle-host/tests/fixtures/views/board.yaml
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w42_u1.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/telemetry.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/views.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w42_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/observe.rs
- confidence: inferred
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-telemetry/src/catalogue.rs
- confidence: cited
  path: crates/spindle-telemetry/src/counters.rs
- confidence: cited
  path: crates/spindle-telemetry/src/frame.rs
- confidence: inferred
  path: crates/spindle-telemetry/src/lib.rs
- confidence: cited
  path: crates/spindle-telemetry/src/port.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs
- confidence: inferred
  path: crates/spindle-telemetry/tests/spindle-telemetry/record.rs
- confidence: inferred
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: inferred
  path: ess/generated/jsonschema
- confidence: inferred
  path: ui/src/api/generated
- confidence: inferred
  path: website/docs/concepts/observe.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T08:20:30Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-11-29T08:20:30Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-11-29T10:23:26Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
# An observed run counts and times every view read, with the rows it returned

## Outcome

Three families per view, at level `view`, labelled with the vocabulary of
`story:observe-label-vocabulary`:

- `spindle_view_reads_total`, a counter of reads by `result` (`answered`, `refused`), labelled
  `component`, `domain`, `kind`, `name` and `result`;
- `spindle_view_read_duration_seconds`, a histogram of each read's evaluation time on the existing
  duration bounds (`DURATION_BOUNDS_US`), answered and refused reads alike;
- `spindle_view_rows_returned_total`, a counter, unit `rows`: the sum of the rows each answered read
  returned (the rows of the answered page, `Listed.rows.len()`, not its `total`; a one-row read adds
  1 when found and 0 when absent).

A read counts through the three entry points every view read passes: `Host::view`,
`Host::listed_with` and `Reader::listed_with`. `Host::list`, `Host::list_with`, `Reader::list` and
`Reader::list_with` go through `listed_with`, so no read counts twice, and the `Reader`'s position
retries (`reader.rs:401`) record once per call. A read is `refused` when the view is found and the
read then fails (`HostError::Parameters`, `Unsupported`, `Store`); a read of a view the host does
not have (`NoView`) is not counted. `HostError::ReadStopped` is not in the list: only the event
reads of `reader.rs:72-104` answer it, never a view read. Each read is emitted as a telemetry
`Record::Viewed` with its start instant.

## Why

The next step of `epic:runtime-observability-depth` after `story:admission-durations`.

Decided when planned (wave 42): the rows are a counter, not a histogram. Every histogram path in
the tree (`Counters`, the metrics text writer, the frame's `HistogramValue.sum_us`, the UI's latency
section) holds microseconds; a rows histogram would change what `sum_us` means on the wire. A
counter of rows is new data in the same `spindle-telemetry/1` frame format, so nothing on the wire
changes. The new `result` label holds values Spindle defines; `ess/domains/observe.yaml:597-598`
gains it in its list of such labels, a description change regenerated into the `MetricLabel`
schema, with no change to any type.

The frame's size bound changes with the catalogue: `FRAME_LIMIT` is derived in
`crates/spindle-telemetry/src/frame.rs:26-41` from the histograms per command, event and entity, and
checked at compile time against 600 histograms and 4,000 counters. Each view adds one histogram
(the read duration) and three counters (answered reads, refused reads, rows returned). The note
gains that per-view term, and the compile-time assert still holds with it; the example catalogue in
the note names a view count.

## Acceptance

- `view_reads_are_counted_by_view` (`crates/spindle-host/tests/spindle-host/telemetry.rs`, the
  rally host): after three `Host::view` reads of `MatchState` and two `Host::list` reads of a list
  view, `spindle_view_reads_total` has those counts under each view's `name` with
  `result="answered"`. It fails before the change (no such counter).
- `a_read_beside_the_host_is_counted_once` (same file): one `Host::reader().listed_with` read adds
  exactly 1 to the same series, and nothing else.
- `rows_returned_follow_the_answer` (same file): `spindle_view_rows_returned_total` equals the total
  number of rows the scripted reads answered.
- `a_refused_view_read_is_counted_as_refused`
  (`crates/spindle-host/tests/spindle-host/views.rs`, the fixture
  `crates/spindle-host/tests/fixtures/views/board.yaml`, `tasks.board.TasksTitled` without its
  required `wanted`): the read counts under `result="refused"`. Rally declares no view with a
  parameter.
- `a_refused_view_read_adds_no_rows` (same file): that read leaves
  `spindle_view_rows_returned_total` unchanged while the `refused` series rises by 1.
- `every_view_read_is_timed` (`telemetry.rs`): the duration histogram's `_count` equals
  `spindle_view_reads_total` summed over both results, and its bucket bounds are
  `DURATION_BOUNDS_US`.
- `a_refused_view_read_is_timed` (`views.rs`, the same fixture and the same refused read of
  `tasks.board.TasksTitled` without `wanted`): the read raises the duration histogram's `_count`
  for that view by 1. It fails when only answered reads are timed.
- `a_read_of_an_undeclared_view_adds_to_no_series` (`views.rs`, beside
  `a_list_of_an_undeclared_view_is_no_view` at `:264`): a `Host::list` and a `Host::view` of
  `tasks.board.Nothing` answer `NoView`, and no `spindle_view_*` series of any view changes. It fails
  when a `NoView` read is counted.
- `crates/spindle-telemetry/src/frame.rs`: the derivation note names one histogram and three
  counters per view, and the compile-time assert of 600 histograms and 4,000 counters still builds.
- `/__spindle/metrics/families` lists the three families at level `view`, with kinds and units
  counter/`none`, histogram/`seconds`, counter/`rows`; `ess/fixtures/observe/metrics/families.json`
  and `FAMILIES` hold 25 families; `ess/domains/observe.yaml` says 25 and names `result` among the
  labels whose values Spindle defines;
  `adversary_w35_u2.rs:77` reads `Some(25)` and
  `the_rules_exception_names_every_label_whose_values_spindle_defines` (`:346`) passes.
- `task check:the_generated_types_have_no_drift` exits 0; every new test runs under 5 s.

## Scope

Derived 2026-11-29 by `story-scoper` at wave/41 `104f6ce49`. Every line is **cited** (read from
the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-host` (the read paths) and `crates/spindle-telemetry`
  (catalogue, counters, record) — cited
- **Files (host):** `crates/spindle-host/src/host.rs` — `Host::view` :2398, `Host::list` :2453,
  `Host::list_with` :2525, `Host::listed_with` :2539, `readable` :3468, `Listed` :3651, `listing`
  :3675, `Component.counters` :914, `Host::reader` :1830 (clones the same `Arc<Counters>` at
  :1843) — cited
- **Files (host):** `crates/spindle-host/src/host/reader.rs` — `Reader::list_with` :357,
  `Reader::listed_with` :370 (the position loop at :401 records once per call), `Read.counters`
  :53 — cited
- **Files (telemetry):** `crates/spindle-telemetry/src/catalogue.rs` — `Source` :48 (add `View`;
  `spindle.observe.CounterSource` already has `view`, `ess/domains/observe.yaml:151`), `Key` :61,
  `catalogue()` :166 (views of each entity the component owns, after :304), `describe` :312 — cited
- **Files (telemetry):** `crates/spindle-telemetry/src/counters.rs` — `Index` :42, `Index::insert`
  :204, `Counters::record` :290; `observe` :256 and `DURATION_BOUNDS_US` :15 unchanged — cited
- **Files (telemetry):** `crates/spindle-telemetry/src/port.rs` — `Record` :26
  (`Record::Viewed` with `started`), a `Sink` helper beside `decided` :340 — cited
- **Files (ingress):** `crates/spindle-ingress/src/observe/metrics.rs` — `FAMILIES` :65
  (`[Family; 22]` becomes 25), `counted` :715 (the `Key` match at :736-776 is exhaustive), test
  `KEPT_LABELS` :845 (add `result`) — cited
- **Files (spec):** `ess/fixtures/observe/metrics/families.json` (22 families; 3 added in `FAMILIES`
  order); `ess/domains/observe.yaml:593-598` (the family count and the labels Spindle defines);
  `ess/generated/jsonschema/schema/types/spindle.observe.MetricLabel.schema.json`, regenerated by
  `task generate:observe`, with `crates/spindle-observe-api` and `ui/src/api/generated` — cited
- **Tests:** `crates/spindle-host/tests/spindle-host/telemetry.rs`,
  `crates/spindle-host/tests/spindle-host/views.rs:234` and
  `crates/spindle-host/tests/fixtures/views/board.yaml`,
  `crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs:37-91`,
  `crates/spindle-telemetry/tests/spindle-telemetry/record.rs:216`,
  `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs` (:77, :346),
  `crates/spindle-cli/tests/spindle-cli/observe.rs` — cited for the first five, inferred for the rest
- **Files (telemetry):** `crates/spindle-telemetry/src/frame.rs:26-41` (the `FRAME_LIMIT`
  derivation note gains one histogram and three counters per view; `mod sizing` and its
  compile-time assert at 600 histograms and 4,000 counters) — cited
- **Also likely:** `crates/spindle-telemetry/src/lib.rs:74-87` (export the result enum) — inferred
- **Not touched:** `crates/spindle-host/src/view.rs` — inferred
- **Documents:** `README.md:145-150`, `CHANGELOG.md`, `website/docs/concepts/observe.md:52-90`,
  `docs/design/observe.md:307-330` — inferred
- **Would collide with:** `story:control-process-metrics` (`metrics.rs` `FAMILIES`, `counted`,
  `KEPT_LABELS`; `observe.yaml:593-598`; the generated observe files;
  `adversary_w35_u2.rs:346`); any unit on `spindle-telemetry`'s `Key`, `Record` or catalogue
- **Safety fact:** a frame carries counters and histograms by name as generic `CounterValue` and
  `HistogramValue` (`counters.rs:76-96`, `frame.rs:77`), so new catalogue entries are new data in
  the same `spindle-telemetry/1` format, and the duration histogram keeps its microsecond meaning —
  step 2, unproven
- **Open:** the catalogue's rule for which component owns a view must match `owner_of`
  (`host.rs:3575`), or reads are recorded as uncatalogued. The implementor shows both agree on
  rally and on the views fixture.

## Delivered

Wave 42, unit U1, merged into wave/42 at e92cf1e8c (unit 6e5518c00, adversary merge 70202d212 of 4a6b58f8a, round 2 791406ea7). The adversary's red case: `play` counted the runtime's own per-tick reads and printed `view.` counters under each frame, unlike the getting-started page.

Changed from the plan, during the wave:

- The runtime gains `Host::view_uncounted`. `play` and a deployed component read the match on each tick through it, so their reads are not client reads and `play` prints no `view.` counter.
- A query value that does not parse is refused 400 before the host reads and is not counted.
- `rows_returned` counts the rows the host read; a `single`-form route answers one of them. The docs say both.
- A compile-time check holds the example catalogue's counters (3,192) under 4,000.
- Outside the planned scope: `crates/spindle-cli/src/component.rs` and `main.rs` (the uncounted reads), `AGENTS.md`, the `play` test, and the regenerated observe projections.
