---
format: aep.planning-md/3
id: story:admission-durations
kind: story
status: implemented
title: An observed run shows how long each component's admission took
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:store-and-kernel-durations
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-host/src/admission.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/host/reader.rs
- confidence: inferred
  path: crates/spindle-host/src/lib.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/admission_durations.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/observe.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ui/src/api/generated
- confidence: cited
  path: website/docs/concepts/observe.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T07:00:16Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "proposed", to: "active", at: "2026-11-29T07:00:16Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "active", to: "implemented", at: "2026-11-29T08:26:27Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":6}}}
---
# An observed run shows how long each component's admission took

## Outcome

`spindle_admission_duration_seconds` is a gauge at level `admission` with the label `component`.
It says how long each component's admission took when the run started. It has one sample per
component and does not move after start.

## Why

Part of `story:store-and-kernel-durations` as filed, split off when wave 39 was planned on
2026-11-29 after the plan critics' round 1. The gauge travels through admission, `Reader` and the
exposition, and reads nothing that the store and decision timing writes. It registers its family in
`metrics.rs` `FAMILIES` and `families.json`, as that story and
`story:request-histogram-operation-labels` (wave 40) did, so it runs after both.

`epic:runtime-observability-depth` promises "a duration histogram at every level ... admission once
per component at start" (`.engineering/planning/epic/runtime-observability-depth.md:24-26`). This
story delivers that level as a gauge with one sample per component, not a histogram. Admission runs
once per component, at start, so a histogram would hold one observation per series and never move;
a gauge says the same with one sample and no buckets.

## Decided when scoped

Both decisions were proposed when the story was filed and are resolved here to lines read at
9d9bfe85d.

- **D1, the hook.** A sibling `admit_timed` beside `admit` (`crates/spindle-host/src/admission.rs:56`)
  returns the placements and one duration per component, and bumps `ADMISSIONS` as `admit` does
  (the test helper `admissions` `:45` reads it). `admit` keeps its signature, so its 8 call sites
  do not change: `host.rs:1130`, `:1161`, `:1184`, `spindle-cli` `database.rs:159`, `egress.rs:107`,
  `replay.rs:104`, `spindle-conformance` `target.rs:211`, `spindle-embed` `lib.rs:77`. Only
  `Host::with_stores` (`host.rs:1152`, `admit` at `:1161`) switches to `admit_timed`: it is the
  path of `run --observe` (`crates/spindle-cli/src/serve.rs:557`). `supplied` (`:1123`) and `open`
  (`:1177`) keep `admit`, and their hosts report no durations. The durations go through `assemble`
  (`:1201`) into a new field of `Host` (`:935`), which `Host::reader` (`:1818`) copies. `Reader`
  (`crates/spindle-host/src/host/reader.rs:34-46`) gets the field and an accessor beside
  `placements` (`:111`). `Host::admitted` (`:1085`) calls no `admit` and reports no durations.
- **D2, the level.** The new `FAMILIES` entry has `level: "admission"`. `exposition`
  (`crates/spindle-ingress/src/observe/metrics.rs:574`) writes the gauge after the component loop
  (`:599-604`), as one `Value::Seconds` sample per component. `component` is already a kept label
  (`metrics.rs:830`), so the aggregated mode needs no change. The `MetricLevel` summary of
  `admission` (`ess/domains/observe.yaml:560-561`) is reworded to include component admission at
  start. `task generate:observe` then updates `spindle.observe.MetricLevel.schema.json`,
  `crates/spindle-observe-api/types.rs` and `ui/src/api/generated/types.ts`.

## Acceptance

- `admission_is_timed_once_per_component` (`crates/spindle-cli/tests/spindle-cli/observe.rs`,
  `RALLY` `:695`): two scrapes give the admission gauge one sample per component, every sample is
  above 0 (a measured duration, not a constant), and the second scrape's samples equal the first's.
  It fails while the gauge is missing or writes 0.
  `Value::Seconds` holds whole microseconds (`metrics.rs:338`); the implementor measures one
  admission first, and if it can read 0 µs the gauge rounds a measured duration up to 1 µs, which
  the case states.
- `observe::the_families_route_lists_what_the_metrics_expose` (`observe.rs:1109`) lists the gauge,
  and `metrics::tests::the_families_are_the_specified_families` (`metrics.rs:771`) holds it equal to
  `ess/fixtures/observe/metrics/families.json`.
- `ess/domains/observe.yaml:592` says 22 families, which
  `the_model_counts_the_families_it_specifies`
  (`crates/spindle-ingress/tests/spindle-ingress/observe.rs:633`) holds equal to `families.json`.
  `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:76` says `Some(22)`.
- The `MetricLevel` summary of `admission` in `ess/domains/observe.yaml` includes component
  admission at start, and `check:the_generated_types_have_no_drift` passes after
  `task generate:observe`.
- A host built through `Host::open` or `Host::supplied` reports no admission durations, and the
  exposition writes no gauge sample for it (a case in `crates/spindle-host/tests`).
- The family is documented where the other families are: a row in the family table of
  `website/docs/concepts/observe.md` (`:52-67`) and a mention beside the family sentence of
  `docs/design/observe.md` (`:307`). `task docs-check` passes.
- `CHANGELOG.md` names the gauge under `### Added`.

## Scope

Derived 2026-11-29 by `story-scoper` at 9d9bfe85d (wave/40). Every line is **cited** (read from the
story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-host` admission and `crates/spindle-ingress` observe metrics — cited
- **Files:** `crates/spindle-host/src/admission.rs` `admit` `:56-82` (component loop `:60-73`), a
  sibling `admit_timed` beside it — cited
- **Files:** `crates/spindle-host/src/host.rs`: `Host` `:935`, `supplied` `:1123`, `with_stores`
  `:1152` (`admit` at `:1161`, the path of `run --observe`, `crates/spindle-cli/src/serve.rs:557`),
  `open` `:1177`, `assemble` `:1201`, `Host::reader` `:1818` — cited
- **Files:** `crates/spindle-host/src/host/reader.rs` `Reader` `:34-46`, accessor beside
  `placements` `:111` and `counters` `:116` — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs` `FAMILIES` `:62` (`[Family; 21]`),
  `exposition` `:574`, gauge written after the component loop `:599-604` — cited
- **Files:** `ess/fixtures/observe/metrics/families.json`, one entry at level `admission` — cited
- **Model:** `ess/domains/observe.yaml:560-561` (`MetricLevel` `admission` summary) and `:592`
  ("The 21 families specified with the vocabulary"); regenerated into `ess/generated/jsonschema`,
  `crates/spindle-observe-api`, `ui/src/api/generated` — cited
- **Tests:** `crates/spindle-cli/tests/spindle-cli/observe.rs` (`RALLY` `:695`, `:1109`);
  `metrics.rs` `:771`; `crates/spindle-ingress/tests/spindle-ingress/observe.rs:633`;
  `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:73-77` — cited
- **Also likely:** `crates/spindle-host/src/lib.rs:29` re-exports `admit`; `admit_timed` needs no
  re-export if only `host.rs` calls it — inferred
- **Documents:** `website/docs/concepts/observe.md` (family table `:52-67`),
  `docs/design/observe.md` (`:307`) — cited (parallel-safety critic, round 1); `CHANGELOG.md` — inferred
- **Would collide with:** any unit that adds or changes a metric family (`FAMILIES`,
  `families.json`, `observe.yaml:592`, `adversary_w35_u2.rs:76`, every regenerated observe file);
  any unit changing `Host` construction or `Reader` fields
- **Safety fact:** `admit` keeps its signature, so its 8 call sites are unchanged; only
  `with_stores` changes behaviour — step 2 (`git grep -n 'admit('`), unproven

## Delivered

Wave 41, unit U2, merged into wave/41 at 0ba682071 (unit f9ce826c8, round 2 53e15ce72, adversary a2faeef3e). The adversary found no red case. Its three cases (aggregated mode, reset, stepping clock) are carried, and round 2 closed its two notes.

Changed from the plan, during the wave:

- The gauge rounds up to a whole microsecond, with a floor of 1 µs. Over 300 debug-build starts per fixture, the shortest admission was 15.9 µs. Release builds were not measured.
- The admission loop takes its derive and match steps as arguments (`admitting_with`). A case with a slow derive and match fails when the timer starts after the derivation; it was shown red with that mutant.
- `README.md` was outside the planned scope. Its metrics list now follows `families.json`, including the scrape-duration family it lacked before.
