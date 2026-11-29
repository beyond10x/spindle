---
format: aep.planning-md/3
id: story:binding-external-timer-durations
kind: story
status: implemented
title: An observed run times binding delivery, external answers and tick lag
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:store-and-kernel-durations
- depends_on: story:metric-families-route
- depends_on: story:control-process-metrics
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-channel/src/endpoint.rs
- confidence: cited
  path: crates/spindle-channel/src/model.rs
- confidence: cited
  path: crates/spindle-channel/src/tcp.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel/adversary.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel/channel.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel/condition.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel/telemetry.rs
- confidence: cited
  path: crates/spindle-cli/src/calls.rs
- confidence: cited
  path: crates/spindle-cli/src/decisions.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/processes.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/control.rs
- confidence: cited
  path: crates/spindle-host/src/decisions.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/tests/fixtures/adversary-w44-u2/domains/desk.yaml
- confidence: cited
  path: crates/spindle-host/tests/fixtures/adversary-w44-u2/domains/ledger.yaml
- confidence: cited
  path: crates/spindle-host/tests/fixtures/adversary-w44-u2/system.yaml
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_links.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w44_u2.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/telemetry.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-observe-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-observe-api/source.schema.json
- confidence: cited
  path: crates/spindle-observe-api/types-report.json
- confidence: cited
  path: crates/spindle-observe-api/types.rs
- confidence: cited
  path: crates/spindle-telemetry/src/catalogue.rs
- confidence: cited
  path: crates/spindle-telemetry/src/counters.rs
- confidence: cited
  path: crates/spindle-telemetry/src/frame.rs
- confidence: cited
  path: crates/spindle-telemetry/src/lib.rs
- confidence: cited
  path: crates/spindle-telemetry/src/port.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/catalogue.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/record.rs
- confidence: cited
  path: crates/spindle-timer/src/lib.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: cited
  path: ess/generated/jsonschema/.ess-output/state.json
- confidence: cited
  path: ess/generated/jsonschema/schema/types/spindle.observe.MetricLabel.schema.json
- confidence: cited
  path: ui/src/api/generated/.ess-output/state.json
- confidence: cited
  path: ui/src/api/generated/source.schema.json
- confidence: cited
  path: ui/src/api/generated/types-report.json
- confidence: cited
  path: ui/src/api/generated/types.ts
- confidence: cited
  path: website/docs/concepts/observe.md
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T10:52:44Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T10:52:45Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-29T15:22:10Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# An observed run times binding delivery, external answers and tick lag

## Outcome

Three more histograms, labelled with the vocabulary of `story:observe-label-vocabulary`
(`component`, `domain`, `kind`, `name`), as the store and view histograms are
(`crates/spindle-ingress/src/observe/metrics.rs:201`, `:249`):

- binding delivery: from an event's envelope leaving the outbox to its command having run at the
  receiving component, per binding; over `tcp` the sending instant travels in the envelope;
- external answer: how long the run took to answer an external cause, per command and source.
  The sources are those of `spindle_external_causes_total`: `world`, `file` and `default`, answered
  in the process by a decider (`crates/spindle-host/src/decisions.rs`,
  `crates/spindle-cli/src/decisions.rs`), and `call` and `unanswered`, where the environment binds
  the cause to an HTTP call (`crates/spindle-cli/src/calls.rs`, `docs/design/spindle.md:430`), so a
  call's time is in the answer's;
- tick lag: from a periodic tick's deadline to its command starting, per binding.

Binding delivery and tick lag are also emitted as telemetry `Record`s with their start instant.

Decided when planned (wave 44, against 77d4de07a):

- D1: `Envelope` (`crates/spindle-channel/src/model.rs:35-52`) gains `sent_at_us`, the sending
  host's wall clock in microseconds since the Unix epoch, as `Option<u64>` with
  `#[serde(default, skip_serializing_if = "Option::is_none")]`. An envelope from a peer that does
  not send it deserializes, is delivered and counted, and is not timed. A redelivery keeps the
  first send's instant.
- D2: `Sender::flush` (`crates/spindle-channel/src/endpoint.rs:214`) takes the sending instant as
  an argument; the host passes its clock's `wall()` (`spindle-timer` `Clock::wall`,
  `ManualClock` in tests) at its two call sites (`crates/spindle-host/src/host.rs:2736`, `:3018`).
  `spindle-channel` gains no clock and no dependency on `spindle-timer`; `story:queue-families`,
  which edits `endpoint.rs` next, inherits this signature.
- D3: the receiver bounds what it times. An instant later than the receiving host's `wall()`
  (the sender's clock ahead) records 0. An instant earlier than the receiving host's start (its
  `wall()` when the host was built) is not timed: the envelope is delivered and counted with no
  delivery sample, as one without the field. So a skewed or forged instant cannot write a
  duration longer than the receiver's own uptime.
- D4: binding delivery and tick lag are catalogue histograms:
  `binding.<binding>.delivery.duration_us` for each event binding whose command the component
  accepts, and `binding.<binding>.tick_lag_us` for each periodic binding it accepts
  (`crates/spindle-telemetry/src/catalogue.rs`). They are written as
  `spindle_binding_delivery_duration_seconds` (level `binding`) and
  `spindle_timer_tick_lag_seconds` (level `timer`), labelled `component`, `domain` (the domain of
  the command the binding invokes; an ESS binding declares no domain of its own), `kind`
  (`binding`) and `name` (the binding's name), read from the
  model as the view histograms read theirs (`metrics.rs:979-995`). Being catalogue-fed, they reach
  the control process of `deploy` through `framed` (`story:control-process-metrics` D12), with
  `placement` appended, and its `FRAMED_FAMILIES`
  (`crates/spindle-control/tests/spindle-control/control.rs:838`) goes from 15 to 17.
- D5: the external answer histogram, `spindle_external_answer_duration_seconds` (level
  `external`), is labelled `component`, `domain` (the command's domain), `kind` (`external`),
  `name` (the external cause, `<command>/<outcome>`, as the topology and `MetricLabel` name it;
  one series per cause and source) and `source` (`world`, `file`, `default`, `call`, `unanswered`, the
  values of `spindle.observe.AnswerSource`). It is timed around the observed decider's whole
  answer (`crates/spindle-cli/src/decisions.rs:59-84`, the call included) and written by the
  served run beside `spindle_external_causes_total` (`metrics.rs:765-771`). Its `source` is not in
  the catalogue, so it is not frame-fed and the control process does not write it (wave 43 D12).
- D6: the three use the existing duration bounds. `/__spindle/metrics/families` lists 28
  families, and the `spindle.observe.MetricLabel` summary counts 28.
- D7: the records are `Record::Delivered` (binding, start instant, duration) and
  `Record::TickLag` (binding, deadline, duration) in `crates/spindle-telemetry/src/port.rs`, sent
  through `Port`; the host's catalogue histograms are fed only by these records (`Counters`
  implements `Telemetry`, `crates/spindle-telemetry/src/counters.rs:309`). The external answer is
  no record: it is written by the served run's host, as its causes are.

## Acceptance

- `binding_delivery_is_timed_per_binding` (`crates/spindle-host/tests/spindle-host/telemetry.rs`):
  after the rally match is opened and ticked in one host, each event binding's delivery histogram
  count equals its delivered count (`spindle_bindings_total{carried="delivered"}`), and its
  series carry `domain`, `kind="binding"` and `name`.
- `an_envelope_over_tcp_is_timed_from_its_sending_instant`
  (`crates/spindle-host/tests/spindle-host/adversary_links.rs`, which sends hand-written channel
  frames to a host's link): the test advances the host's `ManualClock` by 100 ms after the host is
  built, then sends a frame whose `sent_at_us` is the receiving host's injected `wall()`
  minus 40 ms is delivered, and its binding's delivery sample falls in the bucket holding 0.04 s.
- `an_envelope_without_a_sending_instant_is_delivered_untimed` (same file): a frame without
  `sent_at_us` is delivered, its command runs and is counted as delivered, and the binding's
  delivery histogram has no sample; the same holds for a frame whose `sent_at_us` is earlier than
  the receiving host's start (D3).
- `a_sending_clock_ahead_records_zero` (same file): a frame whose `sent_at_us` is 5 s later than
  the receiver's `wall()` records one sample in the lowest bucket.
- `delivered_and_tick_lag_records_are_emitted`
  (`crates/spindle-telemetry/tests/spindle-telemetry/record.rs`, its recording `Telemetry`):
  `Port`'s delivery and tick-lag methods send one `Record::Delivered` and one `Record::TickLag`
  carrying the binding, the start instant or deadline, and the duration given; given to
  `Counters`, they land in `binding.<binding>.delivery.duration_us` and
  `binding.<binding>.tick_lag_us`.
- `external_answers_are_timed_by_source` (`crates/spindle-cli/tests/spindle-cli/`, a served
  `run --observe`): with a decisions file answering one cause and the default another, the
  histogram has one series per source with the counts of `spindle_external_causes_total` for the
  same command and source.
- `tick_lag_reads_the_injected_clock` (`crates/spindle-host/tests/spindle-host/telemetry.rs`):
  with the injected clock advanced 250 ms past a deadline before `Host::advance`, the lag sample
  falls in the bucket holding 0.25 s.
- `/__spindle/metrics/families` lists the three at levels `binding`, `external` and `timer`; the
  families answer validates as `spindle.observe.MetricFamilies` and lists 28 families.
- `control::the_control_process_has_a_series_per_instance` and
  `control::the_control_families_match_its_exposition` pass with `FRAMED_FAMILIES` holding the two
  new catalogue-fed families (17).
- `task check:the_observe_domain_validates` and `task check:the_generated_types_have_no_drift`
  exit 0 on the regenerated projections.

## Shared files

Runs after `story:store-and-kernel-durations` (implemented) and `story:control-process-metrics`
(its `framed`, `FRAMED_FAMILIES` and control tests; `depends_on`). `story:queue-families` edits
`crates/spindle-channel/src/endpoint.rs`, `crates/spindle-timer/src/lib.rs`, `metrics.rs` and
`families.json` too, and runs after this story. In wave 44, U1
(`story:control-binds-instance-listeners`) edits other functions of
`crates/spindle-control/tests/spindle-control/control.rs` and adds a case to
`crates/spindle-cli/tests/spindle-cli/processes.rs`, where this story updates the `Envelope`
literal at `:514`; U1 merges first. This story's `CHANGELOG.md` line goes under `### Added`, U1's
under `### Fixed`.

## Scope

Derived 2026-11-29 by the wave 44 scoping pass against 77d4de07a (`wave/43` with
`story:control-process-metrics` merged). Revision 3 named the files without lines. Every line is
**cited** (read from the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-channel/src/model.rs` `Envelope` (`:35-52`, serde) gains
  the sending instant; `crates/spindle-channel/src/endpoint.rs` `Sender::publish` (`:122-180`)
  stages it, `Sender::flush` (`:214`, gains the instant as an argument) and `redeliver` (`:278`)
  send it, `Receiver::receive` (`:424`) hands it on — cited
- **Files (callers of `Sender::flush` in tests):** `crates/spindle-channel/tests/spindle-channel/channel.rs:308`,
  `condition.rs:59`, `telemetry.rs:105`, `adversary.rs:166,232,363,368,472` — cited
- **Files (Envelope literals):** the new field breaks every `Envelope { .. }` literal:
  `crates/spindle-channel/src/tcp.rs:298`,
  `crates/spindle-channel/tests/spindle-channel/adversary.rs:387`,
  `crates/spindle-cli/tests/spindle-cli/processes.rs:514` — cited; others found by the compiler
  — inferred
- **Files (host):** `crates/spindle-host/src/host/component.rs` `deliver` (`:759`): where a
  delivered envelope's command has run, the delivery is timed; `crates/spindle-host/src/host.rs`
  `advance` (`:2336`): where a periodic tick's command starts, the tick lag (`Tick::deadline`) is
  timed; the two `flush` call sites (`:2736`, `:3018`) pass the clock's `wall()`; the host's
  clock (`:25`, `Clock`, `ManualClock`) and its start instant — cited.
  `crates/spindle-host/src/decisions.rs` (`decide` `:234`, the sources `:41`),
  `crates/spindle-cli/src/decisions.rs` (`answer` `:59-84`, the observed decider) and
  `crates/spindle-cli/src/calls.rs` (the HTTP call, source `call`): where an external answer is
  timed by source — cited
- **Files (timer):** `crates/spindle-timer/src/lib.rs` `Tick` (`:56-63`, `deadline`) — cited
- **Files (telemetry):** `crates/spindle-telemetry/src/catalogue.rs`: `Key` (`:64-160`), the
  binding entries (`:275-318`), the histogram entries (`:378-434`, `Kind::Histogram`) gain
  `binding.<binding>.delivery.duration_us` and `binding.<binding>.tick_lag_us`;
  `crates/spindle-telemetry/src/port.rs` `Record` (`:26-70`) gains the two records and `Port` its
  two methods — cited
- **Files (exposition):** `crates/spindle-ingress/src/observe/metrics.rs`: `FAMILIES` (`:73`, 25
  entries), `counted` (`:843`) and `framed` (`:906`) for the two catalogue histograms with the
  vocabulary labels (as `Key::ViewDuration` `:989`), the served run's external causes
  (`:765-771`) beside which the external answer histogram is written;
  `ess/fixtures/observe/metrics/families.json`; `ess/domains/observe.yaml` (`MetricLabel` summary
  `:586-600`, "The 25 families" `:598`) and the projections `task generate:observe` regenerates
  — cited
- **Files (control):** `crates/spindle-control/tests/spindle-control/control.rs:838`
  `FRAMED_FAMILIES: [&str; 15]` gains the two catalogue-fed families (wave 43 D12) — cited
- **Tests:** `crates/spindle-host/tests/spindle-host/telemetry.rs`,
  `crates/spindle-host/tests/spindle-host/adversary_links.rs` (hand-written frames to a host's
  link), `crates/spindle-telemetry/tests/spindle-telemetry/record.rs`, a served-run case in
  `crates/spindle-cli/tests/spindle-cli/` — cited; the exact spindle-cli module — inferred
- **Documents:** `website/docs/concepts/observe.md` (the families table), `README.md` metrics list,
  `docs/design/observe.md`, `CHANGELOG.md` `### Added` — inferred
- **Would collide with:** U1 (`story:control-binds-instance-listeners`) edits
  `crates/spindle-control/src/control.rs`, the control test file's launch cases (not `:838`) and
  adds a case to `crates/spindle-cli/tests/spindle-cli/processes.rs`, where this story updates the
  literal at `:514`; U1 merges first. Both add a `CHANGELOG.md` line, in different sections.
  `story:queue-families` edits `endpoint.rs`, `spindle-timer/src/lib.rs`, `metrics.rs` and
  `families.json` and runs after this story (its `depends_on`).

## Delivered

Wave 44, unit U2, merged into wave/44 at aaa03cb45 (unit 9f5faec21, adversary merge a92bbe0ae of b8c541752, round 2 e1889e07b). The adversary's blocker: the external answer series wrote `kind="external"` with the command as its name and merged a command's causes per source.

Changed from the plan, during the wave:

- D5: `spindle_external_answer_duration_seconds` is keyed by cause and source, `name` the cause `<command>/<outcome>` as the topology names it, `component` and `domain` those of the command.
- D4: a binding's `domain` label is the domain of the command it invokes; ESS 0.99.2 records no declaring domain for a binding.
- `binding.<b>.tick_lag_us` is the first `binding.*` catalogue name whose source is the timer.
- The frame bound became 720 histograms and 3,500 counters (`FRAME_LIMIT` stays 1 MiB); 720 histograms with 4,000 counters would need 1,086,976 bytes.
- `Host::stepping` resets the run's start, so `run --clock` times its envelopes.
