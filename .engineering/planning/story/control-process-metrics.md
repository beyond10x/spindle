---
format: aep.planning-md/3
id: story:control-process-metrics
kind: story
status: draft
title: The control process of deploy serves the deployment's samples as Prometheus text
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
- depends_on: story:view-read-families
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-control/src/control.rs
- confidence: cited
  path: crates/spindle-control/src/hub.rs
- confidence: inferred
  path: crates/spindle-control/src/lib.rs
- confidence: cited
  path: crates/spindle-control/src/server.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/control.rs
- confidence: inferred
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: inferred
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ui/src/api/generated
- confidence: inferred
  path: website/docs/concepts/observe.md
- confidence: inferred
  path: website/docs/reference/cli.md
revision: 7
---
# The control process of deploy serves the deployment's samples as Prometheus text

## Outcome

The control process `deploy` runs answers `GET /__spindle/metrics` with the samples it already
collects from every instance (`spindle-telemetry/1` frames), as Prometheus text with the same
family names and the vocabulary of `story:observe-label-vocabulary`, plus an `instance` label: the
placement's instance id, which the operator declares and the placement bounds, never an entity
identity. `GET /__spindle/metrics/families` describes them. Both are guarded by the control
process's token and `Host` check, like its API. This is the "later story" of
`docs/design/observe.md` § 7.

## Why

The control process is the one place a `deploy` run's instances report to; today it serves their
samples only as JSON to its UI.

Decided when planned (wave 42; the story runs in wave 43, after `story:view-read-families`, which
edits the same `counted`, `KEPT_LABELS` and `observe.yaml` lines):

- D1: the `MetricLabel` summary of `ess/domains/observe.yaml` (`:579-599`) gains a sentence that
  the control process appends `instance`, whose values come from the placement document. A
  description change; no type and no wire changes.
- D2: the control process exposes the families its frames feed: the catalogue families (commands,
  failures, command duration, decision duration, events, bindings, retries, timer ticks, store rows
  and bytes written, store read and append, and the view families once
  `story:view-read-families` lands), each with `instance` appended. Its `# TYPE` lines and its
  families answer list exactly those.
- D3: a series is written only once something was counted in it (`metrics.rs:20-28`), so the
  acceptance asks that every series carries a placed `instance`, not one series per family.
- D4: counters are cumulative (`spindle-telemetry/src/lib.rs:47-48`, `frame.rs:74-77`), so a
  control counter equals the value in that instance's last frame.
- D5: the hub keeps each instance's last frame outside the 15-minute window, so an instance that
  exited keeps its last values and no counter falls.
- D6: the tests run in `spindle-control` on its `notes` fixture (`seed_note` runs `WriteNote`),
  not on rally, which only `spindle-cli`'s binary tests deploy.
- D7: the paths are `/__spindle/metrics` and `/__spindle/metrics/families`, as a served run's.

## Acceptance

In `crates/spindle-control/tests/spindle-control/control.rs`, on the `notes` fixture:

- `the_control_process_has_a_series_per_instance`: after `seed_note` ran, every series of the
  control process's `/__spindle/metrics` carries an `instance` that names a placed instance, and
  each running instance that executed a command has at least one `spindle_commands_total` series.
  It fails before the change (the route answers the UI fallback).
- `the_control_counts_equal_the_frames`: each `spindle_commands_total` value of an instance equals
  the counter in that instance's last frame the hub received.
- `the_control_metrics_need_the_token`: without the token the route answers `401` (a guard: the
  check runs before routing, so it passes before the change too).
- `the_control_metrics_check_the_host`: with the token and a foreign `Host` the route answers `403`
  (a guard, as above).
- `the_control_families_match_its_exposition`: every family named by a `# TYPE` line of the control
  process's `/__spindle/metrics` is listed by its `/__spindle/metrics/families` with the same kind,
  and the description lists no other family.
- `metrics::tests::the_exposition_is_written_byte_for_byte_as_before` (`metrics.rs:1102`) still
  passes after `counted` takes a catalogue and a frame.

## Scope

Derived 2026-11-29 by `story-scoper` against 104f6ce49 (wave/41). Every line is **cited** (read from
the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-control/src/server.rs`: the routes `match` `:245-276`
  (revision 3 said `:239-262`); the two new arms go before the fallback `_` arm (`:266-275`). The
  Host check (`:226-231`), token check (`:232-234`) and `GET`-only check (`:235-244`) run before
  any route — cited
- **Files:** `crates/spindle-control/src/hub.rs`: catalogues as JSON strings (`:30`, `catalogue`
  `:84-86`), samples as `Value` in the window (`sample` `:108-114`, `history.rs:60-67`, pruned
  `:92-102`); it also keeps each component's `Catalogue` and each instance's last `Frame`;
  `instance` `:64-71` — cited
- **Files:** `crates/spindle-control/src/control.rs`: catalogues built `:216-224`; the frame
  reaches the hub at `Supervisor::frame` `:634-635` — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs`: `counted` (`:715-779`) gains a form
  that reads a `Catalogue` and a frame's counters and histograms; `Samples` (`:407-477`), `Value`
  (`:347-392`) and `families()` (`:282-297`) get a public entry point; `Samples::text`
  (`:461-476`) takes a family filter — cited
- **Files:** `crates/spindle-ingress/src/lib.rs:101` re-export — inferred
- **Tests:** `crates/spindle-control/tests/spindle-control/control.rs` (beside `:411` and `:464`,
  the `notes` fixture `:3-8`, `placement` `:43-65`, `deploy` `:72-96`); the `metrics.rs` unit
  tests — cited
- **Specification:** `ess/domains/observe.yaml` `MetricLabel` summary `:579-599` and
  `MetricFamilies` summary `:548-555`; regenerated `MetricLabel.schema.json`,
  `crates/spindle-observe-api`, `ui/src/api/generated` — cited
- **Documents:** `docs/design/observe.md` § 5 `:136-142` and § 7 `:236-243`;
  `crates/spindle-control/src/lib.rs:39-47`; `crates/spindle-cli/src/cli.rs:796` and
  `website/docs/reference/cli.md:195`; `website/docs/concepts/observe.md:248-256`; `CHANGELOG.md` —
  inferred
- **Not touched:** `ess/fixtures/observe/metrics/families.json`, the `FAMILIES` entries,
  `crates/spindle-telemetry` — cited
- **Would collide with:** `story:view-read-families` (`metrics.rs` `counted`, `KEPT_LABELS`,
  `observe.yaml` `MetricLabel`, the generated observe files); runs after it
- **Safety fact:** a frame's counters and histograms are a `Counters::snapshot()` in catalogue
  order (`spindle-telemetry/src/sender.rs:146-155`), the order `counted` walks
  (`metrics.rs:716-732`), so one writer fed by (`Catalogue`, frame) writes what the served run
  writes for the same counts — step 3, unproven
- **Line numbers:** read at 104f6ce49; `story:view-read-families` moves `metrics.rs` and
  `observe.yaml` lines before this story starts, so the implementor re-reads them.
