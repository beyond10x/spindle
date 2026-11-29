---
format: aep.planning-md/3
id: story:queue-families
kind: story
status: implemented
title: 'An observed run exposes what waits: outbox, unacknowledged envelopes, pending ticks'
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- depends_on: story:metric-families-route
- depends_on: story:binding-external-timer-durations
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Cargo.lock
- confidence: inferred
  path: README.md
- confidence: cited
  path: crates/spindle-channel/src/endpoint.rs
- confidence: cited
  path: crates/spindle-channel/src/outbox.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: inferred
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/host/queues.rs
- confidence: cited
  path: crates/spindle-host/src/host/reader.rs
- confidence: cited
  path: crates/spindle-host/src/lib.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/adversary_links.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w45_u1.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: cited
  path: crates/spindle-ingress/Cargo.toml
- confidence: inferred
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w45_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-timer/src/lib.rs
- confidence: cited
  path: crates/spindle-timer/tests/spindle-timer/adversary_w45_u1.rs
- confidence: cited
  path: crates/spindle-timer/tests/spindle-timer/main.rs
- confidence: cited
  path: crates/spindle-timer/tests/spindle-timer/periodic.rs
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
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T11:56:23Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T11:56:23Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T16:26:08Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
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

No run that serves `/__spindle/metrics` starts a periodic binding today (`crates/spindle-cli/src/cli.rs:669-670`, and `run --component` under wave 45's `story:run-one-component` D1), so `spindle_timer_pending_ticks` is written only once `story:periodic-bindings-in-run` starts them. A deployed run's gauges are `story:deployed-queue-gauges` (D7).

## Decisions

- D1: the host builds a queue snapshot, an immutable value, and publishes it by replacing one
  `Arc` behind a `Mutex` that both sides hold only to clone or replace that `Arc`: the host builds
  the next snapshot before it takes the lock, and the scrape reads the snapshot after it released
  the lock. The host publishes after each publish and flush (`host.rs:2729-2747`, `:3053-3064`),
  after `settle` (`:3120-3129`), at the end of `settle_remote`
  (`crates/spindle-host/src/host/component.rs:779-885`, which `Host::deliver` calls), and after
  `advance`, `start` and `stop`. `Reader` (`crates/spindle-host/src/host/reader.rs:36-50`) holds
  the `Arc` and hands the snapshot to the scrape.
- D2: `Sender::publish` takes the staging instant (`staged_at: SystemTime`), as wave 44's D2 gave
  the channel no clock of its own; the outbox (`crates/spindle-channel/src/outbox.rs:12`) and the
  retry entries keep it, and the host passes `clock.wall()` at `host.rs:2729` and `:3053`. The
  test callers in `crates/spindle-channel/tests/spindle-channel` change with it.
- D3: per component the snapshot holds the number of staged envelopes (outbox and retry) and the
  staging instant of the oldest; the scrape writes the age as the reader's `clock.wall()` minus
  that instant. Unacknowledged envelopes do not count toward the age.
- D4: per periodic binding the snapshot holds `pending_from`, read from the timer by a read-only
  `Timer::pending_from(&self, binding) -> Option<Instant>`: the binding's pending tick's deadline
  when one is set, else its next grid deadline, and none while its tick is open or the binding is
  stopping (the rule of `next_deadline`, `crates/spindle-timer/src/lib.rs:308-318`, per binding).
  The scrape is the one comparison: it writes 1 when `pending_from` is at or before the reader's
  clock, else 0.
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
  `story:deployed-queue-gauges` carries them to `deploy`.
- D8: the snapshot is built by one host function from a component's `Sender`s and the `Timer`; the
  gauges are checked where the scrape writes them: the exposition written from a
  snapshot. Staged envelopes are reached by publishing without flushing, a pending tick by a
  `ManualClock` moved past a deadline without `advance`; the unacknowledged envelopes through a
  host: a one-component host of `notice-source` (`crates/spindle-host/tests/fixtures/adversary/notice`,
  binding `pin-post`, `at_least_once`) whose TCP peer, written by the test, answers `settled`
  without acknowledging.

## Acceptance

- `the_outbox_depth_is_what_waits`: the exposition written from the snapshot of a component with
  three envelopes published and not flushed has `spindle_outbox_envelopes` 3 for that component.
- `the_oldest_envelope_ages_on_the_clock`: in the same exposition, after the `ManualClock` moves
  by 7 s, `spindle_outbox_oldest_age_seconds` is 7.
- `a_pending_tick_is_shown`: the exposition written from the snapshot of a rally host whose periodic
  binding (started with `Host::start` and a `match_id`, `examples/rally/ess/components.yaml:64-66`) has its deadline passed on its `ManualClock`, before `advance`, has
  `spindle_timer_pending_ticks` 1 for that binding, and 0 after `advance`.
- `a_peer_that_does_not_acknowledge_is_seen_by_the_scrape`: on the D8 host, after three `Post`
  commands, the exposition written from `Reader` has `spindle_binding_unacknowledged_envelopes` 3
  for `pin-post`.
- `acknowledged_envelopes_leave_the_gauges`: once the D8 peer acknowledges and the host makes one more call that runs `settle_remote`, the
  `pin-post` series is present at 0 (D5).
- `/__spindle/metrics/families` lists the four gauges at level `queue`.
- The family count is 32 (`metrics.rs` count test, `adversary_w35_u2.rs`).
- `task generate:observe` leaves no diff.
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

## Delivered

Wave 45, unit U1, merged into wave/45 at 386c19834 (unit 2e14fe9e2, adversary merge 13fd6d874 of 8b8dafce5, round 2 b747e8e3f). The adversary's red case: the queue snapshot scanned every envelope in flight once per route and was built on every publish and settle, even where nothing read it.

Changed from the plan, during the wave:

- The snapshot counts unacknowledged envelopes per binding in one pass (`Sender::unacknowledged_by_binding`).
- A host whose snapshot no reader holds builds none: `Reader::without_queues` for a run without `--observe`, `Host::queue_snapshots` counts the snapshots built, and `Host::reader` builds a current one when it hands a reader out.
- The adversary's cost case compares the fastest of 60 alternating snapshots of 100 bindings with 5,000 envelopes and of 10 with 500, bound 30 times (measured 11.1 to 16.0 under load, 160 of 160 runs).
