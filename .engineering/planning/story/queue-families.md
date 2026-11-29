---
format: aep.planning-md/3
id: story:queue-families
kind: story
status: draft
title: 'An observed run exposes what waits: outbox, unacknowledged envelopes, pending ticks'
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
- depends_on: story:binding-external-timer-durations
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: README.md
- confidence: cited
  path: crates/spindle-channel/src/endpoint.rs
- confidence: cited
  path: crates/spindle-channel/src/outbox.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: inferred
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/host/reader.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/adversary_links.rs
- confidence: inferred
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-timer/src/lib.rs
- confidence: inferred
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: ui/src/api/generated
- confidence: inferred
  path: website/docs/concepts/observe.md
revision: 6
---
# An observed run exposes what waits: outbox, unacknowledged envelopes, pending ticks

## Outcome

A served `run --observe` writes four gauges at level `queue`, read at scrape time from a snapshot
the host keeps, labelled with the vocabulary of `story:observe-label-vocabulary`:

- the envelopes staged in a component's outbox and retry queue, and the age of the oldest of them;
- the envelopes sent and not yet acknowledged, per `at_least_once` binding;
- the ticks pending per periodic binding.

Lines are read at 9f5faec21 (`unit/w44-durations`, wave 44's
`story:binding-external-timer-durations`, which this story follows on the same lines).

## Why

`Sender::staged` (`crates/spindle-channel/src/endpoint.rs:319-322`) and
`Sender::unacknowledged` (`:324-327`) count what waits, and `Grid::pending`
(`crates/spindle-timer/src/lib.rs:137`) holds a pending tick, but nothing exposes them. The scrape
reads through `Reader` (`crates/spindle-host/src/host/reader.rs:36-50`) on another thread, which
holds neither the `Sender`s (`host.rs:912`) nor the `Timer` (`host.rs:953`).

In one process the host stages, marks durable and flushes in one sequence (`host.rs:2729-2747`,
`:3053-3064`) and acknowledges each envelope after it runs (`:3120`), so between host calls the
gauges are mostly 0. What waits builds up across processes: these gauges are the source a later
story carries to a deployed run.

## Decisions

- D1: the host keeps a queue snapshot behind an `Arc`, as it keeps `emitted`, and updates it after
  each publish, flush, settle, `advance`, `start` and `stop`; `Reader` exposes it, and the scrape
  computes age and pending against the reader's clock. No lock is taken on the host thread by a
  scrape.
- D2: `Sender::publish` takes the staging instant (`staged_at: SystemTime`), as wave 44's D2 gave
  the channel no clock of its own; the outbox (`crates/spindle-channel/src/outbox.rs:12`) and the
  retry entries keep it, and the host passes `clock.wall()` at `host.rs:2729` and `:3053`. The
  test callers in `crates/spindle-channel/tests/spindle-channel` change with it.
- D3: the age is that of the oldest staged envelope (outbox and retry), on `clock.wall()`;
  unacknowledged envelopes do not count toward it.
- D4: `Timer::pending(&self, now)` (read-only) answers 1 for an active binding whose pending tick
  is set or whose next grid deadline is at or before `now`, and 0 for a stopping binding.
- D5: a series is written from the first scrape that finds it non-zero, then on every scrape,
  at 0 too, remembered by the `Recorder` as `observed_rows` is (`crates/spindle-ingress/src/observe.rs:1001`).
- D6: the families, all kind gauge at level `queue`:
  - `spindle_outbox_envelopes`, labels `component`, unit `envelopes`;
  - `spindle_outbox_oldest_age_seconds`, labels `component`, unit `seconds`;
  - `spindle_binding_unacknowledged_envelopes`, labels `component` (the sender), `domain`,
    `kind="binding"`, `name`, unit `envelopes`;
  - `spindle_timer_pending_ticks`, the same four labels (`component` the accepting one), unit
    `ticks`.
  The family count goes from 28 to 32 (`metrics.rs:73`, `:1120`, `adversary_w35_u2.rs:79`,
  `ess/domains/observe.yaml:598`, `families.json`).
- D7: a deployed run does not carry the gauges: the control process writes none, and telemetry
  frames (`crates/spindle-telemetry/src/frame.rs:105-125`) do not change. Nothing in
  `spindle-control`, `spindle-target` or `crates/spindle-cli/src/component.rs` changes.
- D8: the non-zero states are reached at the source and through the host: a `Sender` whose far
  end does not acknowledge, a `Timer` on a `ManualClock`, and a host whose hand-written TCP peer
  answers `settled` without acknowledging (`crates/spindle-host/tests/spindle-host/adversary_links.rs`),
  read through `Reader`.

## Acceptance

- `the_outbox_depth_is_what_waits`: an `at_least_once` binding whose receiver does not
  acknowledge, after three events, shows outbox depth plus unacknowledged gauge equal to three for
  that binding.
- `acknowledged_envelopes_leave_the_gauges`: once the receiver acknowledges, both series for that
  binding are present at 0 (D5).
- `the_oldest_envelope_ages_on_the_clock`: the age gauge equals the injected clock's distance to
  the staging instant of the oldest staged envelope.
- `a_pending_tick_is_shown`: with a binding's next deadline passed and `advance` not yet called,
  `spindle_timer_pending_ticks` for that binding is 1, and 0 after `advance`.
- `a_peer_that_does_not_acknowledge_is_seen_by_the_scrape`: through `Reader`, the host case of D8
  shows the unacknowledged gauge at the number of envelopes sent.
- `/__spindle/metrics/families` lists the four gauges at level `queue`; the family count is 32;
  `task generate:observe` leaves no diff.
- Each new test ends within 60 s; a peer that withholds `settled` (10 s, `component.rs:62`) is not
  used.

## Scope

Derived 2026-11-29 by one scoping pass, read at 9f5faec21 (`unit/w44-durations`). Every line is
**cited** (read from the story or the tree) or **inferred**.

- `crates/spindle-channel/src/endpoint.rs`: `Sender` `:58-69`, `InFlight` `:44-47`, `publish`
  `:122-182` (gains the staging instant), `staged` `:319-322`, `unacknowledged` `:324-327` — cited
- `crates/spindle-channel/src/outbox.rs`: `Outbox::staged` `:12`, `stage` `:18-20`, `release`
  `:28-37` — cited
- `crates/spindle-channel/tests/spindle-channel`: the test callers of `Sender::publish` — cited
- `crates/spindle-timer/src/lib.rs`: `Grid::pending` `:137`, `Grid::observe` `:384-398`,
  `Timer::due` `:271-302`, `next_deadline` `:308-318`, `stop_binding` `:216-229` — cited
- `crates/spindle-host/src/host.rs`: `Component::sender` `:912`, `Host::timer` `:953`, publish and
  flush `:2729-2747`, `:3053-3064`, `advance` `:2345-2377`, `settle` `:3120-3129`, `reader()`
  `:1836` — cited
- `crates/spindle-host/src/host/reader.rs`: `Reader` `:36-50` — cited
- `crates/spindle-ingress/src/observe/metrics.rs`: `FAMILIES` `:73`, `exposition` `:751-871`,
  the count test `:1114-1120` — cited
- `ess/fixtures/observe/metrics/families.json`, `ess/domains/observe.yaml:598`, and the
  projections `task generate:observe` rewrites (`ess/generated/jsonschema`,
  `ui/src/api/generated`, `crates/spindle-observe-api`) — cited
- `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:79` (the count 28) — cited
- `crates/spindle-ingress/src/observe.rs` (`Recorder`, `observed_rows` `:1001`),
  `crates/spindle-host/src/host/component.rs` (`settle_remote` `:779-885`),
  `crates/spindle-host/tests/spindle-host/adversary_links.rs` — inferred
- `docs/design/observe.md:323`, `website/docs/concepts/observe.md`, `README.md:150`,
  `CHANGELOG.md` `### Added` — inferred
- Not touched: `crates/spindle-control`, `crates/spindle-target`,
  `crates/spindle-ingress/src/listener.rs`, `crates/spindle-cli/src/component.rs`,
  `crates/spindle-telemetry/src/frame.rs` — cited
