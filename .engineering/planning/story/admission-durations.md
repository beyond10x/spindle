---
format: aep.planning-md/3
id: story:admission-durations
kind: story
status: draft
title: An observed run shows how long each component's admission took
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:store-and-kernel-durations
scope:
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-host/src/admission.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: inferred
  path: crates/spindle-host/src/host/reader.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ui/src/api/generated
revision: 3
---
# An observed run shows how long each component's admission took

## Outcome

`spindle_admission_duration_seconds`, a gauge at level `admission` with the label `component`,
says how long each component's admission took when the run started. It has one sample per
component and does not move after start.

## Why

Part of `story:store-and-kernel-durations` as filed, split off when wave 39 was planned on
2026-11-29 after the plan critics' round 1: the gauge travels through admission, `Reader` and the
exposition, and reads nothing the store and decision timing writes. It registers its family in
`metrics.rs` `FAMILIES` and `families.json` like that story, so it runs after it.

## Acceptance

- `admission_is_timed_once_per_component` (spindle-cli `observe.rs`, `RALLY`): two scrapes give the
  admission gauge one sample per component, and the second equals the first.
- `observe::the_families_route_lists_what_the_metrics_expose` lists the gauge, and
  `metrics::tests::the_families_are_the_specified_families` holds it equal to
  `ess/fixtures/observe/metrics/families.json`.
- The `MetricLevel` summary of `admission` in `ess/domains/observe.yaml` includes component
  admission at start, and `check:the_generated_types_have_no_drift` passes after
  `task generate:observe`.

## Scope

Derived 2026-11-29 from the `story-scoper` report of `story:store-and-kernel-durations` at
9e4fdd80f. Every line is **cited** (read from the story or the tree) or **inferred** (a reading
that could be wrong).

- **Files:** `crates/spindle-host/src/admission.rs` `admit` `:56-80` (one iteration per component);
  `Host::with_stores` `crates/spindle-host/src/host.rs:1152` (the path `run --observe` takes,
  `crates/spindle-cli/src/serve.rs:557`) — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs` (`FAMILIES` `:62`, `exposition` `:540`
  writes the gauge) and `ess/fixtures/observe/metrics/families.json` — cited
- **Model:** `ess/domains/observe.yaml:560-561`, the `admission` summary ("what the ingress decides
  before the model runs"); regenerated into `ess/generated/jsonschema`, `crates/spindle-observe-api`,
  `ui/src/api/generated` — cited
- **Also likely:** `crates/spindle-host/src/host/reader.rs:110-120` exposes the durations beside
  `placements` and `counters` — inferred
- **Tests:** `crates/spindle-cli/tests/spindle-cli/observe.rs` — inferred
- **Would collide with:** `story:store-and-kernel-durations` and
  `story:request-histogram-operation-labels` (`metrics.rs`, `families.json`); it runs after the
  first

## Proposed decisions

Taken from the scoper's report for `story:store-and-kernel-durations`; to be confirmed when this
story is scoped for a wave.

- Hooks: a sibling `admit_timed` in `admission.rs` returns the placements and a duration per
  component; `admit` keeps its signature (6 callers); the host keeps the durations and `Reader`
  exposes them; `Host::admitted` (shared admission) has none.
- Level: `admission`, with the `MetricLevel` summary reworded to include component admission at
  start; the observe types are regenerated.
