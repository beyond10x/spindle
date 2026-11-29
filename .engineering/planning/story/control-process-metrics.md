---
format: aep.planning-md/3
id: story:control-process-metrics
kind: story
status: implemented
title: The control process of deploy serves the deployment's samples as Prometheus text
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
- depends_on: story:view-read-families
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: inferred
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-control/src/control.rs
- confidence: cited
  path: crates/spindle-control/src/hub.rs
- confidence: cited
  path: crates/spindle-control/src/lib.rs
- confidence: cited
  path: crates/spindle-control/src/server.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/adversary_w43_u1.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/control.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/main.rs
- confidence: cited
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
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
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T09:46:00Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "proposed", to: "active", at: "2026-11-29T09:46:01Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "active", to: "implemented", at: "2026-11-29T14:11:31Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":5}}}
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
samples only as JSON to its UI, and `GET /__spindle/metrics` answers `404 no route`
(`crates/spindle-control/src/server.rs`, the `_` arm of `handle`).

Decided when planned (D1-D7 in wave 42, D8-D11 in wave 43, after `story:view-read-families`
merged at e92cf1e8c):

- D1: the `MetricLabel` summary of `ess/domains/observe.yaml` gains a sentence that the control
  process appends `instance`, whose values come from the placement document, and `instance` joins
  its list of labels holding values Spindle defines. A description change; no type and no wire
  changes.
- D2: the control process exposes the families its frames feed: the catalogue families (commands,
  failures, command duration, decision duration, events, bindings, retries, timer ticks, store rows
  and bytes written, store read and append, view reads, view read duration, view rows returned),
  each with `instance` appended. Its `# TYPE` lines and its families answer list exactly those.
- D3: a series is written only once something was counted in it, so the acceptance asks that every
  series carries a placed `instance`, not one series per family.
- D4: counters are cumulative (`spindle-telemetry/src/frame.rs`, `Frame::counters`), so a control
  counter equals the value in that instance's last frame.
- D5: the hub keeps each instance's last frame outside the 15-minute window, so an instance that
  exited keeps its last values and no counter falls.
- D6: the tests run in `spindle-control` on its `notes` fixture (`seed_note` runs `WriteNote` on
  `pad-0`), not on rally, which only `spindle-cli`'s binary tests deploy.
- D7: the paths are `/__spindle/metrics` and `/__spindle/metrics/families`, as a served run's.
- D8: the control process writes every series per command (`SeriesMode::PerCommand`); `deploy`
  gains no `--observe-series` flag and writes no `spindle_metrics_series_mode` family.
- D9: `instance` is the last label of every series and of every family's `labels` in the families
  answer; the answer validates as a `spindle.observe.MetricFamilies`, whose summary gains "or the
  control process of `deploy`".
- D10: the hub keeps each component's typed `spindle_telemetry::Catalogue` (built in
  `Control::start` from the IR) beside the JSON it serves, and each instance's last typed `Frame`;
  one public writer in `crates/spindle-ingress/src/observe/metrics.rs` turns (instance, catalogue,
  frame) triples into the exposition, sharing `counted`'s mapping from `Key` to family and labels.
  The hub keeps a frame as an instance's last only where `Supervisor::frame` publishes it as a
  sample: a frame it drops (an instance not running, a peer outside the process group) changes no
  count.
- D11: an instance with no frame yet has no series.
- D12: the families a served run writes that no frame feeds stay with the served run:
  `spindle_admission_duration_seconds`, `spindle_external_causes_total`, `spindle_entity_rows`,
  `spindle_resets_total`, `spindle_bound_refusals_total`, `spindle_seed_commands_total`,
  `spindle_metrics_scrape_duration_seconds`, `spindle_metrics_series_mode` and `spindle_http_*`.
  A frame carries none of them, so the control process cannot write them; carrying them in the
  frame is a change of the telemetry wire and a story of its own. Catalogue keys that
  `story:binding-external-timer-durations` adds reach the control process through `counted`
  (D10); that story raises the family count of this story's test with them.

## Acceptance

In `crates/spindle-control/tests/spindle-control/control.rs`, on the `notes` fixture:

- `the_control_process_has_a_series_per_instance`: after `pad-0`'s seed ran, every sample line of
  the control process's `/__spindle/metrics` carries an `instance` that names a placed instance
  (`pad-0` or `shelf-0`), `pad-0` has at least one `spindle_commands_total` series, and the
  `# TYPE` lines name exactly the 15 families of D2 (no `spindle_metrics_series_mode`, no
  `spindle_http_*` family). It fails before the change: the route answers `404`.
- `the_control_counts_equal_the_frames`: once two successive `sample` messages of `/api/stream`
  for `pad-0` carry the same counters, each `spindle_commands_total{command="<c>",outcome="<o>",instance="pad-0"}`
  value of `/__spindle/metrics` equals the counter named `command.<c>.<o>` in that sample.
- `the_control_metrics_need_the_token`: without the token both routes answer `401` (a guard: the
  check runs before routing, so it passes before the change too).
- `the_control_metrics_check_the_host`: with the token and a foreign `Host` both routes answer
  `403` (a guard, as above).
- `the_control_families_match_its_exposition`: `/__spindle/metrics/families` validates against
  the `spindle.observe.MetricFamilies` schema; every family named by a `# TYPE` line of
  `/__spindle/metrics` is listed with the same kind and `instance` as its last label, and the
  answer lists no other family.

In the crates' unit tests:

- `hub::tests::an_instance_keeps_its_last_counts_past_the_window`: a frame given to the hub, then
  the hub's clock moved past `WINDOW`, the exposition still carries that frame's counter for its
  instance.
- `metrics::tests::a_frame_is_written_as_its_counters_are`: counters recorded on a `Counters`,
  written once through `counted` (the served run's per-command sample lines, without the
  `spindle_resets_total` and `spindle_metrics_series_mode` lines the whole exposition adds) and
  once from a `Frame` of the same snapshot, give
  the same sample lines apart from the `instance` label.
- `metrics::tests::the_exposition_is_written_byte_for_byte_as_before` still passes.

In the specification and the documents:

- The `MetricLabel` summary of `ess/domains/observe.yaml` names `instance` and the control
  process, the `MetricFamilies` summary reads "or the control process of `deploy`" (D9),
  and `task check:the_observe_domain_validates` and `task check:the_generated_types_have_no_drift`
  (the `--check` of `ess/generated/jsonschema`, `crates/spindle-observe-api` and
  `ui/src/api/generated`) exit 0 on the regenerated files.
- `crates/spindle-control/src/lib.rs` and `website/docs/concepts/observe.md` list the two routes
  in their control-process route tables, and `docs/design/observe.md` § 7 no longer calls the
  deployment's Prometheus text a later story.

Every new test ends within 60 s; each deploying test deploys once.

## Scope

Derived 2026-11-29 by the wave 43 scoping pass against e92cf1e8c (wave/42 with
`story:view-read-families` merged). Revision 7 cited 104f6ce49. Every line is **cited** (read from
the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-control/src/server.rs` `handle` (`:225-277`). The Host check
  (`:226-231`), token check (`:232-234`) and `GET`-only check (`:235-244`) run before the routes
  `match` (`:246-277`). The two new arms go before the `_` arm (`:266-276`), which today answers
  `404 no route /__spindle/metrics` because `ui::file` holds no such file — cited
- **Files:** `crates/spindle-control/src/hub.rs` (203 lines): `Hub` keeps catalogues as JSON
  strings (`:30`, `catalogue` `:84-86`) and samples as `Value` in the window (`sample` `:109-114`,
  `History` pruned by its clock). It gains each component's typed `Catalogue` and each instance's
  last `Frame`, kept outside the window; `instance` (`:64-71`) maps an instance to its component;
  unit tests at `:162` — cited
- **Files:** `crates/spindle-control/src/control.rs`: catalogues built from the IR (`:216-224`, a
  typed `spindle_telemetry::Catalogue` before `to_string`; its `Key` is `#[serde(skip)]`,
  `spindle-telemetry/src/catalogue.rs:31-32`, so the JSON form cannot be read back); the frame
  reaches the hub as a `Value` in `Supervisor::frame` (`:612-637`, `hub.sample` `:635`), where the
  typed `Frame` is still in hand — cited
- **Files:** `crates/spindle-ingress/src/observe/metrics.rs` (1,233 lines): `counted` (`:747-829`)
  walks a live `&Counters` snapshot; it gains a form fed by a `Catalogue` and a frame's
  `counters`/`histograms`. `Samples` (`:439-509`), `Value` (`:379-424`), `families()`
  (`:314-329`) and `FAMILIES` (`:66`) are crate-private; a public entry point writes the
  deployment's exposition and its families answer. `Samples::add` takes its label names from
  `FAMILIES` (`:461-464`), so `instance` is appended outside that list — cited
- **Files:** `crates/spindle-ingress/src/lib.rs:101` re-export beside `METRICS_MEDIA` and
  `SeriesMode` — cited
- **Tests:** `crates/spindle-control/tests/spindle-control/control.rs` (834 lines) on the `notes`
  fixture (`:3-8`; `placement` `:43-65` places `pad-0` with `seed_note = "n-1"` and `shelf-0`;
  `deploy` `:72-96`; the guard tests `:411` and `:464`; `validator` `:188` reads the
  `spindle.observe` JSON Schema); `hub.rs` unit tests (`:162`); `metrics.rs` unit tests (`:831`,
  `the_exposition_is_written_byte_for_byte_as_before` `:1159`) — cited
- **Specification:** `ess/domains/observe.yaml` `MetricLabel` summary (`:579-600`; its list of
  labels holding values Spindle defines is `:596-599`) and `MetricFamilies` summary (`:548-553`,
  "a served run" only); regenerated by `task generate:observe` into
  `ess/generated/jsonschema`, `crates/spindle-observe-api`, `ui/src/api/generated` — cited
- **Documents:** `docs/design/observe.md` § 7 (`:238-245`, "stays a later story");
  `website/docs/concepts/observe.md` § The control process route table (`:266-270`);
  `crates/spindle-control/src/lib.rs` route table (`:37-47`, cited); `crates/spindle-cli/src/cli.rs`
  `Deploy` doc (`:802`) and `website/docs/reference/cli.md` § `deploy` (`:189`); `CHANGELOG.md` —
  inferred
- **Not touched:** `ess/fixtures/observe/metrics/families.json`, the `FAMILIES` entries,
  `crates/spindle-telemetry`, `crates/spindle-control/Cargo.toml` (it already depends on
  `spindle-ingress` and `spindle-telemetry`) — cited
- **Would collide with:** nothing in wave 43. `story:firecracker-vm-cases-measured` (wave 42) adds a line under `CHANGELOG.md` `[Unreleased]` `### Added`; wave/43 forks after it merges into `wave/42`, and this story's line goes after it. `story:view-read-families` (`counted`,
  `KEPT_LABELS`, `MetricLabel`) is merged at e92cf1e8c; the line numbers above are read after it.
- **Safety fact:** a frame's `counters` and `histograms` are `Counters::snapshot()` in catalogue
  order (`spindle-telemetry/src/sender.rs:145-155`), of the same types `counted` reads
  (`CounterValue`, `HistogramValue`, `counters.rs:88-105`), so the frame-fed form writes what a
  served run writes for the same counts — cited
- **Names:** a frame counter is named `command.<command>.<outcome>` (`catalogue.rs:368`) where
  `spindle_commands_total` has the labels `command`, `outcome` (`metrics.rs` `counted`
  `Key::Outcome`) — cited
- **Time:** the 12 deploying tests of `control.rs` passed in 0.047 s to 4.058 s each in wave 41's
  gate run (nextest output) — cited

## Delivered

Wave 43, unit U1, merged into wave/43 at 77d4de07a (unit 7f783a927, adversary merge fe405d795 of 5a7e805ab, round 2 13fd9ab12). The adversary's blocker: an older frame read after a newer one replaced it and lowered a served counter 5 -> 2.

Changed from the plan, during the wave:

- The label is `placement`, not `instance` (D1, D9): Prometheus sets `instance` on every scraped series and, with the default `honor_labels: false`, renames an exposed `instance` to `exported_instance`. Its value is the placement id, and it is the last label.
- The hub keeps a frame as an instance's last only when its `sequence` is higher than the one held. An instance relaunched at sequence 0 would not replace it; the control process does not relaunch instances.
- `framed` matches frame values to catalogue entries by name, so a value the catalogue lacks is skipped and the rest are written.
- A frame histogram with the standard bounds and more or fewer counts is written as one series: counts past the last bound go to `+Inf`, missing ones are 0. A histogram with other bounds is skipped.
- `README.md` and `AGENTS.md` name the two routes and the label; `adversary_w35_u2` also reads `deployment_families()`.
- The 1-in-24 wait failure of `the_control_process_has_a_series_per_instance` is taken up by the backlog story `story:control-binds-instance-listeners` (wave 44); 20 of 20 runs passed after round 2.
