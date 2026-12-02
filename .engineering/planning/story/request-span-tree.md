---
format: aep.planning-md/3
id: story:request-span-tree
kind: story
status: implemented
title: An observed run keeps one span tree per request, on request
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:trace-nouns-specified
- depends_on: story:store-and-kernel-durations
- depends_on: story:binding-external-timer-durations
- depends_on: story:view-read-families
- depends_on: story:queue-families
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Cargo.lock
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/decisions.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures
- confidence: inferred
  path: crates/spindle-cli/tests/fixtures/stale-envelope
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w60_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/observe.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/request_spans.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/trace_nouns.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-ingress/Cargo.toml
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/traces.rs
- confidence: cited
  path: crates/spindle-ingress/src/router.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-kpi-api
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-telemetry/src/counters.rs
- confidence: cited
  path: crates/spindle-telemetry/src/lib.rs
- confidence: cited
  path: crates/spindle-telemetry/src/spans.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/main.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/spans.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/generated
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: ui/src/api/generated
- confidence: cited
  path: ui/src/api/shapes.ts
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T22:51:41Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-12-01T22:51:41Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-12-02T01:56:07Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
# An observed run keeps one span tree per request, on request

## Outcome

With `run --observe --observe-traces`, every request the ring records gets a trace in the form
`spindle.observe.Trace` specifies (`spindle-trace/1`). Its `trace_id` is in the request's record at
`GET /__spindle/requests`, and `GET /__spindle/traces/{trace_id}` answers the trace while the record
is in the ring. Without `--observe-traces` no span is collected, no record carries `trace_id`, and
the trace route answers `404`; the request log stays `spindle-requests/1` (trace-nouns D9).

The spans of one request, each one observation of the duration family at its level:

- the root, the `ingress` span: the record's own head-read-to-answer time, `start_us` the record's
  `at` and `duration_us` the record's `duration_us`; `kind` `command` or `view` with the route's
  operation, `console` with no name for a console request, no `kind` for an unrouted one;
- a `command` span per command the request ran, the routed one under the root and each one a
  binding invoked under its `binding` span, one per attempt where a binding retries. Its interval
  is the host's whole call of the kernel, `started` to `started.elapsed()` (`host.rs:2793`,
  `:2831`), the same measurement the `spindle_command_duration_seconds` sample takes
  (`Record::Command`, `host.rs:2833`, `counters.rs:322-337`), store time included, so it holds
  its store and external spans (R12). It is not the `spindle_command_decision_duration_seconds`
  sample (`Record::Decided`, `host.rs:2834`), which leaves the store's time out;
- under a command span, a `store` span per load, scan or append that lands a sample in
  `spindle_store_read_duration_seconds` or `spindle_store_append_duration_seconds`, on whichever
  component's store the command reached, and an `external` span per external cause it asked, with
  `source`;
- a `binding` span per envelope delivered in the process, under the command span whose run staged
  the envelope (trace-nouns D8), from the flush that sent it to its command having run; it starts
  after its parent ends and ends after it;
- a `view` span per view read under the root of a view request.

Results: `ingress` from the record's class (`served` `ok`; `refused`, `not-granted` and `unrouted`
`refused`; `not-served` and `failed` `failed`); `command` `ok`, `refused` for a refusing outcome or
`not_granted`, `failed` for any other kernel error; `store` `ok` (a failed store call lands no
sample and no span); `view` `ok` or `refused` as the read is counted; `binding` the result of its
last attempt; `external` `ok`, or `failed` where nothing answered. A store call with no command open
(a reset's scan, a console request) and anything a seed entry or a tick runs outside a request makes
no span. A binding whose input was unmet sends no envelope and has no span; the record's `unmet`
lists it as today.

Every trace a run writes passes `problems(trace, ir)` (R1-R21) of
`crates/spindle-cli/tests/spindle-cli/trace_nouns.rs:220`. The cases here call it in place, as
`super::trace_nouns::problems`, the way `adversary_w59_u1.rs:13` already does (D7).

## Why

The epic promises "opt-in traces: one span tree per request, its trace id in the request log"
(`epic:runtime-observability-depth`, Outcome) and accepts "With `--observe-traces`, an `OpenMatch`
request's record carries a trace id whose span tree the run answers" (Acceptance). The nouns exist
and are checked (`story:trace-nouns-specified`, Delivered); no run writes them yet
(`docs/design/observe.md:495-511`). `story:otlp-trace-export` exports the trees this story builds,
`story:trace-crosses-processes` carries the parent span id this story keeps per envelope over the
wire, and `story:console-span-waterfall` draws them.

Changes from the draft (revision 4):

- The draft's `children_nest_in_their_parent` ("every span starts no earlier than its parent and
  ends no later") contradicted its own binding placement; it takes trace-nouns D8 (R11-R13): a
  `binding` span starts no earlier than its parent and may end after it.
- The draft kept `crates/spindle-host/src/host.rs` out and planned a start instant on `Record`.
  Every record a store, view or delivery span needs already carries its start
  (`crates/spindle-telemetry/src/port.rs:79`, `:99`, `:113`, `:124`), so `port.rs` is not changed.
  The parent of a `binding` span is known only to the host (`staged_by`, `host.rs:1012`), and the
  stories that edit `host.rs` for durations are implemented, so D1 takes `host.rs`.
- A trace is bounded (D5, D6); the draft named no bound.

## Decisions

- D1 (default A): where a span's parent comes from.
  - A (default): the host opens and closes the `command` and `binding` spans on a span collector
    (`spindle_telemetry::spans`, new), and the collector hangs every other span under the innermost
    one open. `Host::execute` opens a command span before the kernel runs and closes it with the
    result (`host.rs:2793`, `:2831-2834`); each envelope it stages keeps the open command span and
    the flush instant beside the staging command in `staged_by` (`host.rs:1012`, `:2864-2874`,
    `:3184-3194`); `Host::invoke` opens the binding span with that parent and start and closes it
    after the command and its retries ran (`host.rs:2903-2919`). `Counters::record` hands the
    collector each `Record::Stored` and `Record::Viewed` that landed a histogram sample
    (`counters.rs:373-385`, `:401-419`), with its component (`Catalogue::component`). The observed
    decider hands it each external answer with its start (`crates/spindle-cli/src/decisions.rs:161-176`).
    The parentage is the host's own, so retries, escalations and reads of another component's
    store land where they ran, and `story:trace-crosses-processes` replaces the in-process parent
    with one read from the envelope.

    A `staged_by` entry can outlive the request that staged it: `settle_here` returns at the first
    `invoke(...)?` or `acknowledge(...)?` that fails (`host.rs:3252-3265`) and leaves the other
    envelopes in flight with their entries, and only `discard` clears them, on the runaway path
    (`host.rs:3253-3258`, `:3286-3292`). A later request, tick or seed entry then delivers them. So
    a span handle is the pair (arming, index): each arming of a thread's collector takes the next
    value of a per-thread generation counter (a `u64`, never reused within the thread), and the
    collector resolves a parent only where its generation is the one armed now. A parent of another
    generation, or any open on an unarmed thread, opens no span; the collector then marks that
    frame suppressed, so the command the stale envelope invokes, its store and external spans and
    any binding it stages open no span either, until the frame closes. A trace therefore holds no
    span whose parent belongs to another request, and the work a stale envelope does appears in no
    trace: it was caused by a request whose trace is already written.
  - B: no `host.rs` change: rebuild parents from the order of records on the host's thread (store
    records before their `Record::Command`, `Carried` sends after it, `Delivered` after the invoked
    command). Not taken: `Record::Command` has no start (`port.rs:28-35`), a retry or an escalation
    reorders them, and `Delivered`'s start is rebuilt from the civil `sent_at_us`
    (`host.rs:2928-2952`), which a manual clock stands still for.
  - C: the `tracing` or an OpenTelemetry SDK crate. Not taken: a new dependency tree, a second
    instrumentation beside the catalogue, and its span ids are not the W3C form the nouns fix.
- D2 (default A): where the collector lives.
  - A (default): a thread-local collector, armed for one request on the thread that answers it:
    the host's thread in `Exchange::serve` (`router.rs:397-414`, beside `Recorder::serving`) and
    the blocking read thread in `Exchange::read` (`router.rs:331`, spawned at `listener.rs:1451`).
    An unarmed thread pays one thread-local read per histogram sample, allocates nothing and takes
    no lock, so `crates/spindle-telemetry/tests/blocking.rs` (`recording_never_blocks_a_command`,
    `:152`) keeps holding. A `const` thread-local builds on `wasm32` too, where nothing arms it.
  - B: one collector per host behind a mutex. Not taken: a view read on the read thread runs beside
    the host's thread, so two requests' spans would mix, and every record would take the lock.
- D3 (default A): the time of a span.
  - A (default): monotonic instants, written as `start_us = at_us + floor(instant - head)` and
    `duration_us = floor(end - head) - floor(start - head)`, where `head` is the instant the
    listener read the request's head (`listener.rs:1119-1120`) and `at_us` the record's `at`. The
    root is the record's own measurement. Flooring offsets keeps every nesting the instants hold,
    so R11-R13 hold by construction; a binding span is timed from the host's flush instant, not
    from `sent_at_us`.
  - B: the host clock's civil time per span. Not taken: `run --clock` stands still between
    requests, so every span would be 0 wide and a binding span, rebuilt from `sent_at_us`, would
    start after the command it holds (R12).
- D4 (default A): the flag.
  - A (default): `--observe-traces`, a switch that requires `--observe`, on a served `run` only:
    clap refuses it with `--component`, `--stdin`, `--front` and `--scenario` (exit 2), and
    `story:trace-crosses-processes` lifts the `--component` refusal when an envelope carries trace
    context.
  - B: also on `run --component` now. Not taken: a component process sees its deliveries outside
    any request, so its traces would hold no binding span until trace context crosses.
  - C: tracing on with every `--observe`. Not taken: records would carry `trace_id` by default,
    which trace-nouns D9 rules out.
- D5 (default A): which requests are traced, and how long a trace is kept.
  - A (default): every request the ring records, a console and an unrouted one as their ingress
    span alone; the trace is dropped with its record, so `--observe-requests` bounds the traces
    too; a trace keeps at most 256 spans (`SPANS_MOST`), the first 256 opened, a set closed under
    parenthood because a parent opens before its children, so a cut trace still passes `problems`.
    Bound, from the fixture's 251 bytes of JSON per span (2,263 bytes, 9 spans): at the default
    ring of 256 records at most 65,536 spans, at the ring's most, 10,000 records, 2,560,000.
  - B: only requests routed to an operation. Not taken: a record without a trace would need a
    reason the reader cannot see.
  - C: a trace ring of its own size. Not taken: a record could name a trace already gone.
- D6 (default A): how a cut trace says so.
  - A (default): `spindle.observe.Trace` gains `dropped_spans: Optional<Integer>`, `>= 1`, absent
    where every span was kept; the format stays `spindle-trace/1`. Measured on a scratch copy with
    ESS 0.99.2: `ess specify validate --path ess --strict-requires` accepts it (0.06 s);
    `ess generate --kind schema` changes 2 files, `spindle.observe.Trace.schema.json` and
    `.ess-output/state.json`, no other; the schema carries `"minimum": 1`, so `validate-bundle`
    accepts the rally fixture unchanged and one with `dropped_spans: 3`, and refuses `0`. Additive
    for every reader, as trace-nouns' Confidence foresaw.
  - B: no marker. Not taken: a cut trace would read as whole.
  - C: no bound. Not taken: one runaway request holds up to `DELIVERY_LIMIT` (10,000,
    `host.rs:309`) deliveries' spans.
- D7 (default A): where `problems` lives.
  - A (default): where it is, `trace_nouns.rs:220`, already `pub`; the new module calls
    `super::trace_nouns::problems`, as `adversary_w59_u1.rs:13` does. One test binary holds both.
  - B: a module of its own (`trace_rules.rs`). Not taken: moves about 310 lines and rewrites an
    adversary import for no new caller.
  - C: a library crate. Not taken: no product code calls it; the OTLP exporter sends what the run
    built.
- D8 (default A): the ids.
  - A (default): `trace_id` the 32 hexadecimal digits of a v4 UUID (122 random bits; the rightmost
    7 bytes random, as W3C Trace Context level 2 asks), from `uuid`, which `spindle-kernel` already
    uses (`crates/spindle-kernel/Cargo.toml:33`), added to `spindle-ingress` under its `listener`
    feature only (no crate new to `Cargo.lock`); span ids a random 64-bit base per trace plus the
    span's index, written as 16 digits, 0 skipped. The transport-free `route` (browser, Node) gets
    no id code.
  - B: ids drawn from `--mint-seed`. Not taken: a seeded run would repeat trace ids across
    restarts, and an exporter would merge them.
  - C: a per-run counter. Not taken: not unique across the processes of a split run.

## Acceptance

Each case fails before the change, or is named a guard. No case makes a network request beyond
loopback or a model call. Each ends within 60 s; the workspace test step stays within 120 s. Every
build and test goes through the shared build pool; a pool job ends within 10 minutes. New cases go
into the existing test binaries, each a new module with one `mod` line. A served case starts one
`b10x-spindle run` on loopback as `observe.rs:84` does (one process per case, as nextest runs each
test in its own process); a served rally start is under 1 s (inferred:
`run_component::rally_split_matches_one_process` starts three processes in 0.43 s). No new Python.

### Served, `crates/spindle-cli/tests/spindle-cli/request_spans.rs`

Each runs `examples/rally` with `--environment examples/environments/laptop.toml --state <tmp>
--observe --observe-traces` (no `host_context_match_id`, so no tick runs between requests), unless
it says otherwise, and checks every trace it reads with `problems(trace, rally IR)` empty and with
the `spindle.observe.Trace` schema (`jsonschema`, as `trace_nouns.rs:52` builds it). Before the
change `--observe-traces` is unknown, clap exits 2, and `serve` panics on no listening line.

- `request_spans::an_open_match_has_its_spans`: after one `POST /table/commands/OpenMatch`, the
  trace's root is an `ingress` span, `kind` `command`, `name` `rally.table.OpenMatch`, `component`
  `rally-table`, with exactly one `command` span `rally.table.OpenMatch` under it.
- `request_spans::store_spans_sit_under_their_command`: every `store` span's parent is a `command`
  span, and the `OpenMatch` command span holds at least one `read` of `rally.table.Match` and one
  `append`.
- `request_spans::each_span_is_one_sample_of_its_family`: scraping `/__spindle/metrics` before and
  after one `OpenMatch`, the trace's spans, counted by level and labels, equal the rise of these
  counts over the request, and no other claim is made:

  | spans | equal the rise of | interval |
  |---|---|---|
  | `command`, by `name` | `spindle_command_duration_seconds_count{command}` | the sample's own: the same `elapsed` (`host.rs:2831-2833`) |
  | `store` `read`, by `kind`, `name`, `component` | `spindle_store_read_duration_seconds_count` | the sample's own (`Record::Stored`) |
  | `store` `append`, the same | `spindle_store_append_duration_seconds_count` | the sample's own |
  | `binding`, by `name`, `component` | `spindle_bindings_total{carried="delivered"}` of the receiving component | not a sample's |

  Two counts are related but not equal in general, and the case states them as such: on rally in
  one process every envelope carries `sent_at_us` stamped by this host after it started, so
  `spindle_binding_delivery_duration_seconds_count` rises by the same number as the `binding`
  spans; off rally an envelope without `sent_at_us`, or one stamped before the receiver started,
  is delivered and has a span but no sample (`host.rs:2928-2944`), and the span's interval (the
  host's flush to the command having run, monotonic) is never the sample's (civil time less
  `sent_at_us`). The command span is not the `spindle_command_decision_duration_seconds` sample:
  that leaves the store's time out, while the span holds its store spans. Red before: the run does
  not start.
- `request_spans::each_delivery_has_a_binding_span`: the trace has a `binding` span `west-watches`
  and one `east-watches`, `component` `rally-player-west` and `rally-player-east`, each under the
  `OpenMatch` command span and each holding exactly one `command` span of the command it invoked
  (`rally.west.ObserveBall`, `rally.east.ObserveBall`).
- `request_spans::a_reset_makes_no_store_span`: with the console on (the default on loopback), a
  `POST /api/reset` after `OpenMatch` is recorded with a trace of its `ingress` span alone, `kind`
  `console`, though the reset reads the stores with no command open. Inferred: the reset's scans
  of owned entities land store samples, which the case reads as a rise of
  `spindle_store_read_duration_seconds_count` across it; where they land none, the case still
  holds that the trace has one span.
- `request_spans::children_nest_in_their_parent`: every span other than a `binding` span lies within
  its parent; every `binding` span starts no earlier than its parent ends and so ends after it
  (D3); `problems` gives no R11, R12 or R13 line.
- `request_spans::the_root_fits_the_request`: the root's `duration_us` equals the record's
  `duration_us`. Its start is compared at the precision the record serves: `at` is written by
  `spindle_telemetry::timestamp` as `YYYY-MM-DDTHH:MM:SS.mmmZ`, whole milliseconds truncated
  (`crates/spindle-telemetry/src/frame.rs:374-386`), and the root's `start_us` is the same
  `SystemTime` in whole microseconds truncated, so `start_us / 1000` (integer division) equals
  `at` read as milliseconds since the Unix epoch, exactly.
- `request_spans::the_record_names_its_trace`: the record's `trace_id` is 32 lowercase hexadecimal
  digits; `GET /__spindle/traces/{trace_id}` answers `200` with `format` `spindle-trace/1` and that
  `trace_id`; two requests have two ids.
- `request_spans::a_view_request_has_a_view_span`: a `GET` of rally's `MatchState` route after the
  match opened answers a trace of an `ingress` span `kind` `view` and one `view` span
  `rally.table.MatchState`, `result` `ok`, under it. Inferred: the route template is read from
  rally's derived routes.
- `request_spans::the_trace_leaves_the_ring_with_its_record`: with `--observe-requests 1`, after a
  second request the first `trace_id` answers `404` and the second `200`.
- `request_spans::the_trace_route_answers_get_only`: `POST` to a known trace answers `405` with
  `Allow: GET`; an unknown 32-digit id, a 31-digit one and `../requests` answer `404`.
- `request_spans::without_traces_no_trace_id`: with `--observe` alone, after `OpenMatch` no record
  carries `trace_id`. Guard: holds before the change.
- `request_spans::without_traces_the_route_answers_404`: with `--observe` alone, `GET` and `POST`
  of `/__spindle/traces/{id}` answer `404` for any id. Guard: holds before the change, where every
  unmatched path under the prefix is `Reserved::Other` (`observe.rs:146-156`) and answers
  `not_found()` whatever the method (`observe.rs:1448-1453`); after it, without the flag, the
  `Trace` route answers `404` to every method too, the `405` of
  `the_trace_route_answers_get_only` only where the run traces.
- `request_spans::an_external_span_carries_its_source`: on `crates/spindle-cli/tests/fixtures/served-review`
  (the IR `trace_nouns.rs:801` reads) with `--decisions` on a file the case writes into its temporary
  directory, as `adversary_external_answers.rs:194-229` does, a `probe.review.Submit` request's
  trace holds one `external` span under the `Submit` command span, `name`
  `probe.review.Submit/<outcome>`, `source` `file`.
- `request_spans::a_retried_delivery_holds_each_attempt`: on
  `crates/spindle-cli/tests/fixtures/adversary-served-cascade-retry` (an `on_failure: retry`
  binding, `system.yaml:42`), the bound command's `binding` span holds one `command` span per
  attempt, each `refused` or `failed` but the last, and the binding span's result is the last
  attempt's. Inferred: the fixture's request makes the bound command refuse.
- `request_spans::a_stale_envelope_opens_no_span_in_a_later_request`: drives `settle_here`'s
  early return (`host.rs:3252-3265`). Request 1 stages two envelopes in one process and the first
  `invoke` fails with a host error, so the run answers it `5xx` and the second envelope stays in
  flight with its `staged_by` entry; request 2, of another command, settles and delivers it. The
  trace of request 2 passes `problems`, every `parent_span_id` names a span of that trace, and it
  holds no `binding` span of the stale envelope's binding and no span of the command that envelope
  invoked; the trace of request 1 passes `problems` too. Red before: the run does not start; after
  D1 A without the generation check, request 2's binding span would take request 1's span index as
  its parent (R10 or R9). The fixture is new, `crates/spindle-cli/tests/fixtures/stale-envelope`:
  a command whose event two bindings carry, the first to a command whose run makes `invoke` fail
  outside the kernel. Inferred: in one process `invoke` fails only on a channel error or
  `ChannelError::NotPublished` (`host.rs:2853-2876`, `:3182-3196`); the router refuses an
  escalation into an unpublished event at build (`crates/spindle-channel/src/route.rs:123-136`),
  though ESS 0.99.2 accepts that shape (measured on a scratch copy of
  `tests/fixtures/adversary_escalate`: `valid`). Whether a command's own emitted event can reach
  `NotPublished` is not established. Where no specification reaches the early return, the case
  makes the first `invoke` fail through a `#[doc(hidden)]` test hook beside
  `Host::staged_envelopes` (`host.rs:3278-3283`, already read by tests only), and the
  implementor's report says which of the two it took.
- `request_spans::observe_traces_requires_observe` and
  `request_spans::observe_traces_is_refused_with_component`: exit 2 before anything is loaded,
  naming the flag.

### In process, `crates/spindle-telemetry/tests/spindle-telemetry/spans.rs`

- `spans::an_unarmed_thread_keeps_no_span`: records through `Counters` on a thread never armed
  leave nothing to take. Red before: `spindle_telemetry::spans` does not exist.
- `spans::a_store_sample_lands_under_the_open_command`: armed, a command opened, a `Stored` record
  is kept under it with `access`, `kind`, `name` and the counters' component; with no command open
  it is not kept.
- `spans::an_armed_thread_does_not_see_another_threads_records`: a record on a second thread is not
  in the first thread's spans.
- `spans::a_parent_from_another_arming_opens_no_span`: arming 1 opens a command span and keeps
  its handle; arming 1 is taken; arming 2 opens a binding span under that handle, a command span
  inside it and a store sample inside that: none is kept, and arming 2's own command span, opened
  after the suppressed frame closed, is kept at the top, where the ingress span becomes its
  parent. The same handle opened on an unarmed thread opens nothing. Every parent in arming 2's
  spans is a span of arming 2.
- `spans::the_first_spans_most_are_kept_and_the_rest_counted`: opening `SPANS_MOST + 10` spans
  keeps the first `SPANS_MOST` and counts 10 dropped; a child opened under a dropped span is
  dropped.

### Specification, projections and UI

- `task check:the_observe_domain_validates` passes with `dropped_spans` on ESS 0.99.2;
  `task check:the_generated_types_have_no_drift` passes on what `task generate:observe` wrote.
- `task check:every_fixture_answer_validates_against_its_schema` validates the trace fixture
  unchanged (measured).
- `check:ui`: `traceShape` (`ui/src/api/shapes.ts:336`) gains `dropped_spans` as optional;
  `vue-tsc` fails before, `Shape<T>` requiring every field (`ui/src/lib/conform.ts:23-26`).

### Guards

- `trace_nouns::*` and `adversary_w59_u1::*` pass unchanged, `problems` included.
- `observe::the_request_log_lists_a_scripted_sequence_newest_first` and
  `observe::the_request_log_reads_as_its_specified_type` pass unchanged: no `trace_id` without the
  flag.
- `observe::the_exposed_families_are_the_specified_families` and the families route pass
  unchanged: no family is added, `ess/fixtures/observe/metrics/families.json` is not touched.
- `blocking::recording_never_blocks_a_command` passes unchanged (D2).
- The runtime lane does not move: `task check:kpi` holds `kpi/baseline/runtime.json` exactly. Its
  workloads call `Host::submit` and `Host::advance` directly
  (`crates/spindle-host/tests/spindle-host/figures.rs:184-193`, `:419-476`), so no collector is armed;
  an unarmed sample allocates nothing, so `runtime.rally.allocations` (109,581) and
  `runtime.notes.allocations` (1,477) stay, and the larger `staged_by` value adds no allocation per
  insert.
- The test lane: `test.workspace.tests` (2,919) rises by the new cases, taken in with the wave;
  `test.workspace.step_ms` and `test.workspace.slowest_ms` stay in their bands. The report names
  each new case's measured time, and any case over 5 s by name.
- `task docs-check` (the generated CLI reference), `cargo fmt -- --check` and
  `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.

### Measured and derived

- Cost of tracing on rally, derived from `kpi/baseline/runtime.json`, not timed: the match runs 87
  commands, 437 store calls and 66 envelopes with 109,581 allocations, about 1,260 per command. A
  traced command adds at most 1 command span, 5.0 store spans (437 / 87, an upper bound: hooks are
  store calls too) and 0.76 binding spans, about 6.8 spans; at one amortised allocation per span
  (labels shared, not copied), under 0.6 % of a command's allocations. The `OpenMatch` fixture's
  tree has 9 spans and 2,263 bytes of JSON.
- Untraced cost: one thread-local read per histogram sample and per host span call, nothing else.

## Scope

Every line reference is read at ff2b35a4. **Cited**: read in the tree. **Inferred**: a reading
that could be wrong.

### Telemetry

- `crates/spindle-telemetry/src/spans.rs` (new): the thread-local collector (arm, take, open,
  close, the innermost open span, `SPANS_MOST`, the dropped count, the per-thread arming
  generation and the suppressed frame of D1 A); a span handle is (generation, index); raw spans
  hold level, access, kind, name, component, start and end instants, result and parent index;
  names shared, not copied. Inferred (names).
- `crates/spindle-telemetry/src/counters.rs`: `Record::Stored` (`:373-385`) and `Record::Viewed`
  (`:401-419`) hand a landed sample to the collector, with `self.catalogue.component`
  (`:203`). Cited.
- `crates/spindle-telemetry/src/lib.rs`: `mod spans;` beside `:66-73`, its exports beside
  `:86-101`. Cited.
- `crates/spindle-telemetry/src/port.rs`: not changed; `Stored`, `StoreTime`, `Decided`, `Viewed`
  and `Delivered` carry `started` (`:79`, `:90`, `:99`, `:113`, `:124`). Cited.

### Host

- `crates/spindle-host/src/host.rs`: `staged_by` (`:1012`) keeps the staging command's open span
  and flush instant; `execute` (`:2761-2879`) opens the command span at `:2793` and closes it after
  `:2831` with the result of `:2811-2828`, and passes both into the `staged_by` inserts at
  `:2864-2872`; `publish` (`:3169-3198`) the same for an escalation's envelopes (`:3184-3192`);
  `invoke` (`:2903-2919`) opens the binding span (component `envelope.to`) from `staged_by` before
  `attempt` and closes it after `time_delivery` with the last attempt's result. `attempt`
  (`:2964-3143`), `settle_here` (`:3244-3276`) and the view reads (`:2524-2538`, `:2715-2729`) are
  not changed: their spans come through the counters, and a stale `staged_by` entry left by
  `settle_here`'s early return is answered by the collector's generation check, not by the host.
  Only where no specification reaches that early return, a `#[doc(hidden)]` test hook beside
  `Host::staged_envelopes` (`:3278-3283`) makes the next `invoke` fail
  (`a_stale_envelope_opens_no_span_in_a_later_request`). Cited.

### Ingress

- `crates/spindle-ingress/src/observe.rs`: `Reserved` (`:101-127`) gains `Trace`, `of` (`:146-156`)
  matches `["traces", _]`; `reserved` (`:1390-1460`) answers it from the recorder, `404` without
  traces or for an unknown or malformed id, `405` for another method; `Answered` (`:474-481`)
  carries the collected spans; `Record` (`:561-581`) and `Record::json` (`:583-632`) gain
  `trace_id`, written only where present; `Ring` (`:636-678`) holds the traces by id and whether
  the run traces; `Recorder::record` (`:809-891`) takes the head instant, builds the trace with the
  ingress root and drops a trace with its record (`:883-885`). Cited.
- `crates/spindle-ingress/src/observe/traces.rs` (new): raw spans to `spindle-trace/1` JSON: ids
  (D8), D3's times, `domain` and `component` from the IR as the topology reads them (an external
  span's and a command's the accepting component, a binding's the invoked command's domain), order
  by `start_us` then parent first, `dropped_spans`. Inferred.
- `crates/spindle-ingress/src/router.rs`: `Exchange::serve` (`:397-414`) and `Exchange::read`
  (`:331-345`) arm the collector where the recorder traces and put what it took into `Answered`.
  Cited.
- `crates/spindle-ingress/src/listener.rs`: `handle` (`:1112-1137`) passes `started` (`:1120`) to
  `Recorder::record` (`:1135`). Cited.
- `crates/spindle-ingress/src/surface.rs`: a `tracing` builder beside `observing_series`
  (`:1821-1836`). Cited.
- `crates/spindle-ingress/Cargo.toml`: `uuid` (v4) under the `listener` feature. Cited; the lock
  entry is inferred.

### CLI

- `crates/spindle-cli/src/cli.rs`: `observe_traces` after `observe_series` (`:688-709`),
  `requires = "observe"`; added to the `stdin` conflicts (`:490-510`), the `front` conflicts
  (`:1440-1455`) and refused with `component` (D4 A). Cited.
- `crates/spindle-cli/src/main.rs`: passed at `:392-399` into `serve::Serving`; the `--component`
  arm (`:286-316`) does not read it. Cited.
- `crates/spindle-cli/src/serve.rs`: `Serving` gains `observe_traces` beside `:125-129`; the surface
  is made tracing at `:525-530`. Cited.
- `crates/spindle-cli/src/decisions.rs`: `Observed::decide` (`:161-176`) hands the collector the
  external span from `started` and `took`. Cited.

### Specification and UI

- `ess/domains/observe.yaml`: `Trace` (`:700-716`) gains `dropped_spans`, its summary the bound;
  the `Trace` summary (`:703-709`) and `RequestRecord.trace_id`'s (`:504-509`) say the flag. Cited.
- Regenerated by `task generate:observe` (`Taskfile.yml:431-437`): `ess/generated/jsonschema` (2
  files, measured), `crates/spindle-observe-api`, `ui/src/api/generated`. Cited.
- `ui/src/api/shapes.ts`: `traceShape` (`:336`) gains `dropped_spans`. Cited.

### Tests

- `crates/spindle-cli/tests/spindle-cli/request_spans.rs` (new), one `mod` line in `main.rs`
  beside `mod trace_nouns;` (`:152`). Inferred: rally's view route template.
- `crates/spindle-telemetry/tests/spindle-telemetry/spans.rs` (new), one `mod` line in `main.rs`.
  Cited (binary); inferred (module).
- `crates/spindle-cli/tests/fixtures/stale-envelope` (new): the specification
  `a_stale_envelope_opens_no_span_in_a_later_request` serves. Inferred.

### Documents

- `docs/design/observe.md`: the routes table (`:339-345`) gains `GET /__spindle/traces/{trace_id}`;
  the bullet "A trace is specified, not served yet" (`:495-511`) becomes the served trace with
  D1-D8; § 9 (`:312-316`) marks this step done. Cited.
- `website/docs/concepts/observe.md` (§ "A served run's metrics and request log", `:40-190`): the
  flag, the route, the bound. `website/docs/reference/cli.md` regenerated (`task docs-generate`).
  Cited.
- `README.md` (`:122-186`): the flag and the route beside the topology. Cited.
- `AGENTS.md`: the `ess/` row (`:22`, "not served yet" goes), `spindle-telemetry` (`:31`, the span
  collector), `spindle-host` (`:32`, command and binding spans), `spindle-ingress` (`:38`, the
  trace route), `spindle-cli` (`:40`, `--observe-traces`). Cited.
- `CHANGELOG.md`: one entry under `## [Unreleased]` (`:7`), `### Added` (`:9`). Cited.

## Would collide with

Shared everywhere: `CHANGELOG.md`, `AGENTS.md`, `Cargo.lock`, `kpi/baseline/test.json`,
`crates/spindle-cli/tests/spindle-cli/main.rs` and
`crates/spindle-telemetry/tests/spindle-telemetry/main.rs`: every story that adds an entry, a
dependency, a test or a test module. By name (scopes read at ff2b35a4):

- `story:settle-error-keeps-report`, `story:periodic-bindings-retry-on-failure`,
  `story:refused-ticks-in-dead-letters`, `story:request-id-idempotency`,
  `story:due-ticks-after-a-failing-tick`, `story:node-export-clock-and-seeds`,
  `story:service-worker-host-matches-run`, `story:wasi-timers-driven` (drafts): `host.rs`;
  `settle-error-keeps-report` and `periodic-bindings-retry-on-failure` touch `attempt` and
  `settle`, next to `invoke`; a change to `settle_here`'s early return there changes the path
  `a_stale_envelope_opens_no_span_in_a_later_request` drives, so that story keeps the case green
  or names why it changes it. Not in the same wave.
- `story:settle-error-keeps-report`, `story:spindle-spec-cites-source-by-symbol`,
  `story:telemetry-frame-capacity` (drafts): `ess/domains/observe.yaml` and the regenerated files;
  `telemetry-frame-capacity` also `counters.rs` and `lib.rs`. Not in the same wave.
- `story:otlp-trace-export` (draft): `cli.rs`, `serve.rs`; it `depends_on` this story.
- `story:trace-crosses-processes` (draft): `observe/traces.rs`, the collector's parent; it rests on
  this story (`depends_on` through it).
- `story:kubernetes-render`, `story:kubernetes-scrape-marks` (drafts): `cli.rs`, `main.rs`.
- `story:seed-step-prints-its-escalations` (draft): `serve.rs`.
- `story:console-span-waterfall` (draft): reads the trace route and `traceShape`; no shared write.

This story runs alone among the `host.rs` and `observe.yaml` stories of its wave.

## Not in this story

- OTLP export, resource attributes, the mapping of `kind` and `result` to OTLP's
  (`story:otlp-trace-export`).
- Trace context on an envelope, a span whose parent another process holds, `problems`' branch for
  a part of a trace (D8 of `story:trace-crosses-processes`), `--observe-traces` on `run --component`.
- Spans for ticks, seed entries and deliveries outside a request; a `timer` or `queue` span.
- Clearing the `staged_by` entries `settle_here` leaves on an early return (`host.rs:3252-3265`):
  a pre-existing behaviour (the later delivery still reports the staging command as `caused_by`);
  this story only keeps such an entry out of every trace (D1 A).
- Sampling, span events, links, persistence of traces across a restart (epic, Not in this epic).
- A metric family for traces; the console's waterfall (`story:console-span-waterfall`).
- Traces in the browser and Node hosts (`spindle-embed`, `spindle-wasm`, `spindle-node`).

## Confidence

- High: the nouns take `dropped_spans` and the schema projects it as stated (measured).
- High: the start instants the spans need exist on the records and the host holds the parent of
  every in-process delivery (cited).
- Medium: the served-review and cascade-retry fixtures drive an external span and a refused retry
  through one request (inferred from the fixtures' names and `system.yaml:42`).
- Medium: tracing adds under 1 % of a traced command's allocations (derived from KPI figures, not
  timed).
- Low: a specification reaches `settle_here`'s early return in one process; if none does,
  `a_stale_envelope_opens_no_span_in_a_later_request` uses the doc-hidden hook it names, and
  `spans::a_parent_from_another_arming_opens_no_span` holds the generation check either way.

## Delivered

Wave 60, unit U1, merged into wave/60 at 9a5d8cf6 (unit 107e20b3, adversary cases b9a864e9 merged at 0c1a85f4, round 2 a5e17a16). A served `run` given `--observe-traces` beside `--observe` keeps one span tree per recorded request: the ingress span from the request record, a `command` span per command the request ran, `store`, `view` and `external` spans under their command, and a `binding` span per envelope delivered in the process under the command that staged it. The request record names it in `trace_id`, the reserved trace route answers it while its record is in the ring, and a trace over 256 spans keeps 255 and the root and counts the rest in `dropped_spans`. Every trace the cases write passes the `Trace` schema and the trace rules of wave 59. The flag is refused beside `--component`, `--stdin`, `--front` and `--scenario` (exit 2). With tracing off nothing allocates on the unarmed path and the runtime KPI lane is unchanged: rally 109,581 allocations, 437 store calls, 21 host turns.

The adversary found two defects, both fixed in round 2: a dead-letter replay through the console wrote command and external spans into a console trace, which D5 keeps to its ingress span (F1, console requests no longer arm the collector); a command emitting another domain's event wrote a store append span that failed R21 (F2, R21 accepts the emitting component on an event append, with a mutant case that an append naming neither the owner nor the emitter still fails). Round 2 also reads the tracing flag without the ring lock and builds a trace outside it (F4). The adversary's note that a runaway request counts one envelope delivered that never ran is pre-existing and filed as `story:runaway-delivered-count`.

Changed from the plan, during the wave:

- The arming generation comes from one process-wide counter, not one per thread.
- The stale-envelope case runs a specification (`crates/spindle-cli/tests/fixtures/stale-envelope`) that reaches the early return in one process; no test hook was added.
- R21's change is stated in the `Span.component` summary of `ess/domains/observe.yaml` and its generated trees.
- The workspace test count rose from 2919 to 2950.
