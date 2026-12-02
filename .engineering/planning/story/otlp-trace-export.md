---
format: aep.planning-md/3
id: story:otlp-trace-export
kind: story
status: implemented
title: An observed run exports its spans over OTLP
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:request-span-tree
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-capability/src/environment.rs
- confidence: cited
  path: crates/spindle-capability/src/lib.rs
- confidence: cited
  path: crates/spindle-cli/Cargo.toml
- confidence: cited
  path: crates/spindle-cli/src/calls.rs
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/otlp.rs
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/otlp/rally-open-match.json
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w61_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/egress.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/otlp_export.rs
- confidence: cited
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_environment.rs
- confidence: cited
  path: crates/spindle-kpi-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-kpi-api/source.schema.json
- confidence: cited
  path: crates/spindle-kpi-api/types-report.json
- confidence: cited
  path: crates/spindle-kpi-api/types.rs
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-observe-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-observe-api/source.schema.json
- confidence: cited
  path: crates/spindle-observe-api/types-report.json
- confidence: cited
  path: crates/spindle-observe-api/types.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/metrics/families.json
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: ui/src/api/generated
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-12-02T01:10:07Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-12-02T01:10:08Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-12-02T03:09:54Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
# An observed run exports its spans over OTLP

## Outcome

A served `run --observe --observe-traces` on an environment whose `[observe]` table names an
`[http.<name>]` call as `otlp_traces` sends every trace its ring records to that call as OTLP/HTTP
with JSON encoding (`ExportTraceServiceRequest`, `Content-Type: application/json`), from a thread
of its own, in batches. Each exported span is the span `GET /__spindle/traces/{trace_id}` answers
for the same id, mapped as D3 states: the same W3C ids, `start_us` and `duration_us` as Unix
nanoseconds, the label vocabulary as `spindle.*` attributes, `result` as OTLP status, one resource
per component.

The request path never waits for the export: the listener thread hands each trace to a bounded
queue without blocking, and a trace that finds the queue full is dropped. A call that fails (no
connection, a timeout, any status but `2xx`) drops its batch. Every exported, failed and dropped
trace is counted in a new family, `spindle_trace_exports_total{exported}`, and the run prints one
stderr line when exports start failing and one when they succeed again. An unreachable or stalled
collector changes no answer, no record and no trace the run serves.

The call is made as every `[http.<name>]` call is (`crates/spindle-cli/src/calls.rs:1-27`):
`https://` verified against the platform's roots or the table's `ca_file`, `http://` to loopback
only, `secret_env` sent as a bearer token, bounded by `timeout_ms`. No crate is added.

## Why

The epic promises "opt-in traces: one span tree per request, its trace id in the request log,
export over OTLP, and a trace that follows an event from one component process to another"
(`epic:runtime-observability-depth`, Outcome). The operator accepted the tracing set in order on
2026-12-01 (D58 A): `story:trace-nouns-specified` (delivered, wave 59), `story:request-span-tree`
(wave 60, on `wave/60` at 9a5d8cf6, not on `main` yet), this story, then
`story:trace-crosses-processes`, each through its own plan critics. D58 A lifts the exclusion
"OTLP export" of `epic:runtime-observability` and the epic's hold on this story, so the draft's
acceptance tag is answered; the coordinator may drop it with the next move.

What exists at 9a5d8cf6:

- Every recorded request has a trace in `spindle-trace/1`, built on the listener thread before the
  ring's lock is taken (`crates/spindle-ingress/src/observe.rs:930-947`) and kept by id beside its
  record (`:963-967`, dropped with it `:995-1002`). The ids are W3C's already: a v4 UUID's 32
  hexadecimal digits and a random 64-bit base plus the span's index
  (`crates/spindle-ingress/src/observe/traces.rs:124-131`), times in microseconds from the record's
  `at` (`:135-186`), `dropped_spans` where the collector cut the trace (`:197-202`,
  `crates/spindle-telemetry/src/spans.rs:40`).
- trace-nouns D3 fixed the id form so that "OTLP/JSON and a `traceparent` header write ids in this
  form, so `story:otlp-trace-export` ... pass[es] them on unchanged"; D4 fixed OTLP's times as
  `start_us * 1000` and `(start_us + duration_us) * 1000` nanoseconds; D6 left OTLP's span kind and
  span name to the exporter; D7 left the mapping of `SpanResult` to OTLP status to it.
- A served run already sends HTTP from threads of its own: `[egress]` posts each bound event to an
  `[http.<name>]` call through `Call::post` (`crates/spindle-cli/src/calls.rs:386-410`), JSON with
  `Content-Type: application/json` (`:444`), on hyper's HTTP/1 client and rustls, both already in
  `crates/spindle-cli/Cargo.toml`.
- No OpenTelemetry, `prost`, `tonic` or `tracing` crate is in `Cargo.lock` (336 packages, the
  exact figure `build.lock.packages` of `kpi/baseline/build.json` holds). No `deny.toml` exists.

Changes from the draft (revision 3):

- The draft's `--otlp <url>` flag could not carry a CA file or a secret, and would have needed a
  second URL check beside `Call::new`. D2 takes the environment's `[http.<name>]` table, the one
  place a run's outbound calls are declared. An `[http.<name>]` table no `external.` key and no
  `[egress]` entry names is refused today (`HttpUnused`,
  `crates/spindle-capability/src/environment.rs:209-217`, `:440-442`), so a flag naming a call
  could not work either; the environment's own `[observe]` table names it.
- The draft put the exporter in `spindle-ingress` with "the `hyper` client already in the lock
  file". `spindle-ingress` enables hyper's `server` only
  (`crates/spindle-ingress/Cargo.toml`, `listener` feature) and builds for the browser and Node
  hosts; the client, TLS and secret handling live in `spindle-cli`'s `calls.rs`. D7 splits it: the
  hand-off and the counts in `spindle-ingress`, the mapping and the transport in `spindle-cli`.
- The draft counted dropped batches; D6 counts traces, the unit a reader compares with
  `spindle_http_requests_total`.

Changes from round 0 of the plan critics:

- Acceptance reads `sent` (`an_open_match_reaches_the_receiver`), and two new served cases show a
  `503` and a timeout counted `failed`, and the stderr line on recovery; the stalled case keeps a
  `timeout_ms` above its own length and ends by killing the run, so D5's end wait never applies.
- The OTLP/JSON envelope is pinned: D3 names its fields, and a committed example of the rally
  fixture is checked byte for byte (`crates/spindle-cli/tests/fixtures/otlp/rally-open-match.json`).
- D4 keys `spindle.dropped_spans` on the first span (whose parent is not in the list), not on "the
  root", so a part of a trace held by a component process reads the same.
- Not in this story says that export from `run --component` has no owner yet and goes to
  `story:trace-crosses-processes`'s refresh.
- Scope names `observe.yaml:812-813` ("The 32 families"), which the 33rd family changes.

## Decisions

- D1 (default A): encoding, transport and dependency cost.
  - A (default): OTLP/HTTP with JSON encoding, written by hand with `serde_json` (about 150 lines
    in `crates/spindle-cli/src/otlp.rs`, inferred), posted by the existing `Call::post`. No crate
    added: `build.lock.packages` stays 336 and `build.lock.duplicates` 14 (exact, held by
    `task check:kpi`). OTLP/HTTP collectors accept `application/json` on `/v1/traces`; trace and
    span ids in OTLP/JSON are hexadecimal, not base64, which is the form the trace already holds.
  - B: OTLP/HTTP protobuf from `opentelemetry-proto` 0.31.0 and `prost` 0.14.3, posted by `Call`
    with a protobuf content type. Measured by offline resolution in a scratch crate: 64 packages,
    26 not in the lock (22 new names, 4 more duplicates), among them `tonic`, `tower-*`,
    `tracing`, `opentelemetry_sdk` pulled by the proto crate's features. Not taken: the bytes on
    the wire are smaller, but `build.lock.packages` (336 to about 362) and `build.lock.duplicates`
    (14 to about 18) go worse, exact figures that need an `authorized_by`.
  - C: the OpenTelemetry SDK, `opentelemetry` + `opentelemetry_sdk` + `opentelemetry-otlp` 0.31.0
    with `http-proto` and its blocking `reqwest` client. Measured the same way: 124 packages, 61
    not in the lock (55 new names), `reqwest`, `url`, `idna` and the ICU tables, `prost`, `tonic`,
    `tower`, `tracing`. Not taken: `build.lock.packages` about 397 (+18 %), duplicates about 20;
    `artefact.release.*.published_binary_bytes` estimated +1.5 to 3 MB (3 to 6 % of 46.2 MB, over
    the lane's 1 % band; inferred, not built); `build.gate.test_build_ms` (median 122.7 s) rises by
    the compile of those crates (inferred); a second HTTP client and TLS stack beside `calls.rs`;
    and the SDK's span model would be a second instrumentation beside the collector
    (request-span-tree D1 C, not taken for the same reason). A new external dependency family:
    the operator's to approve, if wanted.
  - D: OTLP/gRPC. Not taken: needs HTTP/2 and `tonic`, more than C.
- D2 (default A): how export is configured.
  - A (default): the environment document. A new optional table `[observe]` with one key,
    `otlp_traces = "<call>"`, naming an `[http.<call>]` table of the same document. Refused when
    the document is read, as `[egress]` is (`check_egress`, `environment.rs:361-376`): a call the
    document does not declare, a call whose method is not `POST`, any other key in `[observe]`
    (`deny_unknown_fields`). A call `otlp_traces` names counts as used (`HttpUnused`, `:440`).
    The format stays `spindle-environment/1`: the table is additive, and an older runtime refuses
    a document carrying it, as it refused `[egress]` (`Environment` is `deny_unknown_fields`,
    `:100-128`). A served `run` exports only with `--observe-traces`; without it the run prints
    one stderr line (`[observe] otlp_traces is not exported: run --observe-traces`) and continues.
    `run --component`, `--front`, `--stdin` and `--scenario` refuse `--observe-traces` already
    (`crates/spindle-cli/src/cli.rs:490-512`, `:1405-1418`, `:1452-1475`), so they never export;
    they ignore the table without a line. No new flag.
  - B: a flag `--observe-otlp <URL>` beside `--observe-traces`. Not taken: no CA file and no
    secret without two more flags, and a second URL check beside `Call::new`.
  - C: the OpenTelemetry environment variables (`OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` and the
    rest). Not taken: export would turn on by a variable no Spindle document shows, and the
    variables' header and TLS options are a second configuration of what `[http.<name>]` holds.
- D3 (default A): how a trace maps to OTLP.
  - A (default): one `ExportTraceServiceRequest` per batch, in OTLP/JSON's field names:
    `{"resourceSpans": [{"resource": {"attributes": [...]}, "scopeSpans": [{"scope": {"name",
    "version"}, "spans": [...]}]}]}`; a span has exactly `traceId`, `spanId`, `parentSpanId`
    (absent where the span has no `parent_span_id`), `name`, `kind`, `startTimeUnixNano`, `endTimeUnixNano`,
    `attributes` and `status`; an attribute is `{"key", "value": {"stringValue"}}` or
    `{"key", "value": {"intValue"}}`; `status` is `{"code"}`. Keys are written sorted, as
    `serde_json` writes a map without `preserve_order` (its lock entry has no `indexmap`), so the
    bytes are fixed and `crates/spindle-cli/tests/fixtures/otlp/rally-open-match.json` holds them
    for the rally fixture (Acceptance, Mapping).
    - Resource: one `ResourceSpans` per component among the batch's spans, in first-seen order:
      `service.name` the span's `component`, `service.namespace` the system's name (`ir.system()`),
      `telemetry.sdk.name` `b10x-spindle`, `telemetry.sdk.version` the workspace version
      (`CARGO_PKG_VERSION`). A span with no `component` (the root of a console or unrouted
      request) goes to the resource whose `service.name` is the system's name. A split run
      (`story:trace-crosses-processes`) then names each process the same way it names the
      component here.
    - Scope: one `ScopeSpans`, `name` `b10x-spindle`, `version` the workspace version.
    - Ids: `traceId`, `spanId`, `parentSpanId` the trace's strings unchanged; a span without
      `parent_span_id` has no `parentSpanId`.
    - Times: `startTimeUnixNano` `start_us * 1000`, `endTimeUnixNano`
      `(start_us + duration_us) * 1000`, each a decimal string (proto3 JSON's 64-bit form).
    - Name: the level, then the access at `store`, then the span's `name` where it has one:
      `ingress rally.table.OpenMatch`, `store append rally.table.BallMoved`,
      `binding west-watches`; a console root `ingress console`; an unrouted root `ingress`.
    - Kind (integers, as OTLP/JSON writes enums): `ingress` 2 (server); `command`, `store`, `view`
      1 (internal); `binding` 5 (consumer: it receives an event after its parent committed);
      `external` 3 (client) where `source` is `call`, 1 otherwise.
    - Status: always written, `{"code": 0}` (unset) for `ok` and `refused`, `{"code": 2}`
      (error) for `failed`, no `message`. A refusal is the model's
      decision, not a fault of the runtime, as a `4xx` leaves a server span unset in OpenTelemetry's
      HTTP conventions; `spindle.result` keeps the three words.
    - Attributes, each a `stringValue`, present where the span has the field: `spindle.level`,
      `spindle.kind`, `spindle.name`, `spindle.domain`, `spindle.component`, `spindle.access`,
      `spindle.source`, `spindle.result`. Nothing else: the label rule of `MetricLabel` holds on the
      wire too (no identity, actor, path value, input or payload).
  - B: one resource for the run, `service.name` the system, the component an attribute. Not
    taken: a backend's service map would show one node per run, and a split run would name its
    processes differently from the one-process run.
  - C: `ok` as status code 1 (ok) and `refused` as 2 (error). Not taken: every refusing outcome
    a model declares would read as an error in a backend's error rate.
- D4 (default A): `dropped_spans`.
  - A (default): an attribute of the trace's first span, `spindle.dropped_spans`, an `intValue`
    (a decimal string), present exactly where the trace has `dropped_spans`. The first span is the
    one whose parent is not in the list: in a served run the ingress span, which has no parent; in
    a part of a trace a component process holds (`story:trace-crosses-processes`), its `binding`
    span, whose parent another process holds (trace-nouns D8). Keyed so, the attribute reads the
    same in both, and the consumer does not reopen this decision. OTLP has no count of a trace's
    dropped spans: `droppedAttributesCount`, `droppedEventsCount` and `droppedLinksCount` count a
    span's own parts, and `partialSuccess.rejectedSpans` is the collector's answer.
  - B: a resource attribute. Not taken: a resource spans several traces of a batch.
  - C: not exported. Not taken: a cut trace would read as whole in the backend.
- D5 (default A): where the exporter runs, its bounds, and a collector that is down.
  - A (default): one thread per run, `spindle-otlp`, with a current-thread tokio runtime for
    `Call::post`, started after the host opens beside the egress (`serve.rs:673-677`).
    - Hand-off: `Recorder::record` passes each trace it inserted, an `Arc` the ring shares, to a
      `sync_channel` with `try_send` after the ring's lock is released; never `send`. Full or
      closed: the trace is dropped and counted. The listener thread takes no other lock and makes
      no allocation for it beyond the `Arc`'s count.
    - Bound: the queue holds at most `--observe-requests` traces (256 by default, 10,000 at most),
      the ring's own bound, so export at most doubles what traces hold: at the default ring and
      the fixture's 251 bytes per span, 9 spans, about 0.6 MB queued; at the bound of 256 spans per
      trace, about 16 MB at the default ring.
    - Batches: the thread waits for one trace, takes whatever else is queued up to 64 traces
      without waiting, and posts them as one request; no timer. Under load traces queue while a
      post is under way, so batches form by themselves; at rest a trace leaves at once.
    - Failure: a post that fails drops its batch, counted `failed`; no retry in this story. The
      next post waits a pause that doubles from 100 ms up to the call's `backoff_cap_ms` (5 s by
      default), reset by a success, as the egress lanes pause (`egress.rs:56-57`); meanwhile new
      traces fill the queue and then drop. A stalled collector holds the thread at most
      `timeout_ms` (1 to 30,000) per post.
    - End: step 2 of the run's end order (`serve.rs:933-948`) also halts the exporter: it leaves
      after the post under way, at most the call's `timeout_ms`, as each egress lane does; traces
      still queued are not sent. Only a run that ends through that order (a signal, a rejecting
      seed) makes this wait; a killed run makes none, and the served cases end so.
  - B: retry a failed batch (OTLP asks clients to retry on 429, 502, 503, 504). Not taken here:
    a retried batch holds the queue for the next ones; a later story can add it with the
    collector's `Retry-After`.
  - C: post on the listener thread. Not taken: a stalled collector would hold every request.
- D6 (default A): what the run says about export.
  - A (default): a new family `spindle_trace_exports_total`, a counter at level `ingress`, unit
    `none`, label `exported` with values `sent`, `failed` and `dropped`, counting traces; a series
    written from its first count, as the families' rule is (`metrics.rs:23-31`). The 33rd family
    of `FAMILIES` (`metrics.rs:81`) and of `ess/fixtures/observe/metrics/families.json`, after
    `spindle_metrics_series_mode`; `exported` joins the labels whose values Spindle defines, in
    `MetricLabel`'s summary (`ess/domains/observe.yaml:794-821`) and in `KEPT_LABELS`
    (`metrics.rs:1464-1494`). Not one of `FRAMED`: the control process of `deploy` does not write
    it. Beside it, one stderr line when a post fails after a success (or as the first post),
    naming the call by its table name and the reason `Call::post` gives, never the URL, and one
    when a post succeeds after a failure.
  - B: stderr lines only. Not taken: a scraper cannot alert on a line.
  - C: reuse an existing label (`carried`, `counted`). Not taken: their values mean envelopes and
    seed entries.
- D7 (default A): where the code lives.
  - A (default): `spindle-ingress` holds the hand-off and the counts, behind its `listener`
    feature: `Surface::exporting_traces(capacity)` beside `Surface::tracing`
    (`surface.rs:1839-1850`), returning the receiving end, `TraceExports` (its `batch`, and
    `counted(sent, failed)` back into the ring). `spindle-cli` holds the mapping and the thread in
    `src/otlp.rs`, beside `calls.rs`, and calls `Call::post`. The browser and Node hosts build no
    exporter.
  - B: everything in `spindle-ingress`. Not taken: it would need hyper's client, rustls' client
    side and the secret handling `calls.rs` already has.
- D8 (default A): which traces are exported.
  - A (default): every trace the ring records, a console or unrouted request as its ingress span
    alone, as the trace route answers them (request-span-tree D5 A).
  - B: only traces of a routed command or view. Not taken: a trace the route answers would be
    missing from the backend for no reason the reader sees.

## Acceptance

Each case fails before the change, or is named a guard. No case makes a network request beyond
loopback or a model call: the collector is a stub on 127.0.0.1 in the test. Each case ends within
5 s (expected: a rally start under 1 s, the failing, timeout and stalled cases under 3 s) and
within the runner's 60 s
kill; the workspace test step stays within 120 s. Every build and test goes through the shared
build pool; a pool job ends within 10 minutes. New cases go into the existing test binaries: one
new module with one `mod` line in `crates/spindle-cli/tests/spindle-cli/main.rs` beside
`mod request_spans;` (`:129`), and unit cases in the files they test. One `b10x-spindle run` per
served case, as `request_spans.rs` starts one; nothing expensive is made per case. No Python.

### Served, `crates/spindle-cli/tests/spindle-cli/otlp_export.rs`

The module runs its own receiver, modelled on `egress::Webhook` (`egress.rs:45-175`), on
`127.0.0.1:0`: it records each request's line, headers and JSON body, and answers the status it
holds at the time (`200` unless the case sets another, as `Webhook::answer_with` does), or, when
told, reads the request and never answers. A case ends by dropping its run, which kills the child
(`Served`, `crates/spindle-cli/tests/spindle-cli/observe.rs:76-81`), so D5's end wait, which only a
run ending on a signal or a rejecting seed makes, never lengthens a case. Each case writes an environment into its temporary
directory with laptop's `[provides]` (as `egress::environment` writes one, `egress.rs:179-195`),
`[observe] otlp_traces = "otlp"` and `[http.otlp]` (`POST`, `http://127.0.0.1:<port>/v1/traces`,
`timeout_ms = 2000`), and runs `examples/rally` with `--state <tmp> --observe --observe-traces`.

Every received span is checked by the case's own statement of D3, not by the product's mapping:
for each span of a received body, the span of `GET /__spindle/traces/{traceId}` with the same
`spanId` exists and has the same parent, `startTimeUnixNano == start_us * 1000`,
`endTimeUnixNano == (start_us + duration_us) * 1000`, the name, kind and status D3 gives its level,
access, name, source and result, exactly the `spindle.*` attributes of its fields, and sits in the
resource whose `service.name` is its `component` (the system's name where it has none); and the
received spans of each trace id are as many as the route's.

Before the change every served case is red: the environment's `[observe]` table is an unknown
field, and `run` exits 1 before listening.

- `otlp_export::an_open_match_reaches_the_receiver`: within 5 s of one
  `POST /table/commands/OpenMatch`, the receiver got exactly one `POST /v1/traces` with
  `Content-Type: application/json`; its spans all carry the record's `trace_id` and pass the
  check above; its resources are `rally-table`, `rally-player-west` and `rally-player-east`, each
  with `service.namespace` `rally`, and its scope is `b10x-spindle` at `CARGO_PKG_VERSION`; the
  scrape then holds `spindle_trace_exports_total{exported="sent"} 1` and no `failed` or `dropped`
  series. One request makes one trace: rally's two binding deliveries run in this process inside
  the request (`request_spans::each_delivery_has_a_binding_span`), and with no
  `host_context_match_id` no tick runs between requests (`request_spans.rs:7-8`).
- `otlp_export::every_exported_trace_is_the_one_the_route_answers`: after an `OpenMatch`, a read
  of rally's `MatchState` route and a console `GET /api/model`, every trace id the receiver got
  is one a record names, each passes the check above, the view's trace holds a `view` span of kind
  1, and the console's root is `ingress console` in the resource `rally`.
- `otlp_export::an_unreachable_receiver_drops_and_counts`: `[http.otlp]` names a loopback port
  nothing listens on (bound, then closed). `OpenMatch` answers `202` and its record and trace read
  as in `request_spans::an_open_match_has_its_spans`; within 5 s the scrape holds
  `spindle_trace_exports_total{exported="failed"} 1` and no `sent` series; stderr holds one line
  naming the call `otlp` and not its port.
- `otlp_export::a_failing_receiver_counts_and_recovers`: the receiver answers `503`. After one
  `OpenMatch`, within 2 s the scrape holds `spindle_trace_exports_total{exported="failed"} 1`
  and stderr one line naming the call `otlp` and the status `503`. The case sets the receiver to
  `200`, waits 300 ms (past the first pause of 100 ms, D5), sends a second `OpenMatch`; within
  2 s the receiver got that request's trace, the scrape holds `failed 1` and `sent 1`, and stderr
  holds one more line, saying the call `otlp` succeeds again. Red before: the run does not start.
- `otlp_export::a_receiver_past_its_timeout_counts_failed`: the receiver reads each request and
  never answers; `timeout_ms = 500`. After one `OpenMatch`, answered within 1 s, the scrape holds
  no `failed` series before 400 ms and `spindle_trace_exports_total{exported="failed"} 1` within
  2 s, and no `sent` series. Red before: the run does not start.
- `otlp_export::a_stalled_receiver_holds_no_request`: the receiver never answers; the run has
  `--observe-requests 2` and `timeout_ms = 2000`. Six `OpenMatch` requests (six match ids), sent
  one after another, are all answered within 1 s of the first (the listener never waits on the
  exporter), and the scrape right after, still inside the 2 s the first post is held, holds
  `spindle_trace_exports_total{exported="dropped"}` of at least 1 (at most one post under way and
  two traces queued of six) and no `failed` series. The case then drops the run: it waits for no
  timeout and makes no end wait.
- `otlp_export::the_call_carries_its_secret`: `[http.otlp]` with `secret_env`, the variable set on
  the child; the receiver saw `Authorization: Bearer <value>`.
- `otlp_export::without_observe_traces_nothing_is_exported`: the same environment with `--observe`
  alone: the run prints the D2 line and listens; within 1 s of an `OpenMatch` the receiver got
  nothing, and the scrape holds no `spindle_trace_exports_total` series.

### Environment, `crates/spindle-capability/src/environment.rs` (`mod tests`, `:616`)

- `an_otlp_traces_call_is_used`: a document whose only use of `[http.collector]` is
  `[observe] otlp_traces = "collector"` reads, and `otlp_traces` is `collector`. Red before:
  unknown field `observe`.
- `an_undeclared_otlp_traces_call_is_refused`: `otlp_traces = "nosuch"` is refused naming
  `[observe]` and `nosuch`. Red before: unknown field.
- `an_otlp_traces_call_not_post_is_refused`: `[http.collector]` with `method = "GET"` is refused
  naming the call. Red before: unknown field.
- `an_unknown_observe_key_is_refused`: `[observe] traces = "collector"` is refused. Guard: refused
  before too, for another reason.

### Mapping, `crates/spindle-cli/src/otlp.rs` (`#[cfg(test)] mod tests`)

Red before: the module does not exist. Each reads `ess/fixtures/observe/traces/rally-open-match.json`
(9 spans) or a copy changed in the case.

- `otlp::tests::the_fixture_maps_span_by_span`: the request the rally fixture maps to, with the
  system `rally` and the version `0.0.0` passed in (so a release does not change it), written
  with `serde_json::to_string_pretty` and a final newline, equals byte for byte the committed
  example `crates/spindle-cli/tests/fixtures/otlp/rally-open-match.json` (new, read with
  `include_str!`). A run with `SPINDLE_RECORD=1` writes it again, as `console_pages.rs:11-12,35`
  does for the console fixtures; without it a difference fails. The example is reviewed once,
  against the OTLP/JSON encoding, as the place the envelope is pinned, and the case also asserts
  the envelope by name, so a recorded example cannot drift from it unnoticed:
  - the top level has exactly `resourceSpans`; each entry exactly `resource` (exactly
    `attributes`) and `scopeSpans`; each scope entry exactly `scope` (exactly `name`, `version`)
    and `spans`;
  - each span exactly `traceId`, `spanId`, `name`, `kind`, `startTimeUnixNano`,
    `endTimeUnixNano`, `attributes`, `status`, and `parentSpanId` on every span but S1;
  - each attribute exactly `key` and `value`, `value` exactly one of `stringValue` (a string) or
    `intValue` (a decimal string); `status` exactly `code` (an integer); `kind` an integer;
  - three resources, `service.name` `rally-table` with S1 to S5, `rally-player-west` with S6 and
    S7, `rally-player-east` with S8 and S9, each with `service.namespace` `rally`; S1 kind 2, S2
    kind 1, S6 kind 5; S3's name `store read rally.table.Match`; S2's `startTimeUnixNano`
    `"1764547200000040000"` (`1764547200000040 * 1000`); every `status` `{"code": 0}`.
- `otlp::tests::a_failed_span_is_an_error_and_a_refused_one_is_not`: S7 set to `failed` gives code 2,
  `refused` code 0, both with `spindle.result`.
- `otlp::tests::an_external_span_answered_by_a_call_is_a_client`: an `external` span with
  `source` `call` gives kind 3, with `file` kind 1.
- `otlp::tests::a_cut_trace_names_its_dropped_spans`: `dropped_spans: 3` gives S1, the span whose
  parent is not in the list, `spindle.dropped_spans` `intValue` `"3"` and no other span the
  attribute; the fixture as it is gives none.
- `otlp::tests::a_part_of_a_trace_keys_dropped_spans_on_its_first_span`: a copy holding S6 and S7
  only (S6's parent S2 not in the list) with `dropped_spans: 2` gives S6 the attribute and keeps
  S6's `parentSpanId` (D4).
- `otlp::tests::a_batch_groups_spans_by_service`: two traces in one batch give one resource per
  component, spans in trace order, then span order.

### Hand-off, `crates/spindle-ingress/src/observe.rs` (`mod tests`, `:1740-`)

- `observe::tests::a_full_export_queue_drops_and_counts`: a tracing recorder exporting into a
  queue of 1 that nothing drains records three requests; each `record` returns, the ring holds
  three traces, and the counts are 2 `dropped`. Red before: no export hand-off exists.

### Guards

- `request_spans::*`, `trace_nouns::*` and `adversary_w59_u1::*` pass unchanged: the trace route
  answers what it answered.
- `egress::*` and the HTTP cause cases (`http_cause::*`, `tls_cause::*`) pass unchanged:
  `Call::post` is not changed; `calls.rs` gains one accessor, `Call::name`.
- `observe::the_exposed_families_are_the_specified_families`, the families route cases and
  `metrics::tests::an_aggregated_scrape_drops_the_specified_labels` pass with the 33rd family in
  `FAMILIES` and `families.json` and `exported` in `KEPT_LABELS`.
- `blocking::recording_never_blocks_a_command` passes unchanged.
- `task check:the_observe_domain_validates`, `check:the_generated_types_have_no_drift` and
  `check:every_fixture_answer_validates_against_its_schema` pass on what `task generate:observe`
  wrote after the `MetricLabel` summary change.
- KPI, `task check:kpi`: `build.lock.packages` 336 and `build.lock.duplicates` 14 unchanged
  (exact); the runtime lane unchanged (its workloads call `Host::submit` and `Host::advance` with
  no recorder); `test.workspace.tests` (2,950) rises by the new cases, taken in with the wave;
  `test.workspace.step_ms` (65,200) and `slowest_ms` (13,094) stay in their bands. The report
  names each new case's measured time, and any case over 5 s by name.
- `task docs-check`, `cargo fmt -- --check` and
  `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.

### Measured and derived

- Dependency cost of D1's options, measured 2026-12-02 by `cargo generate-lockfile --offline` in a
  scratch crate against the registry cache, compared by name and version with `Cargo.lock` at
  9a5d8cf6: A 0 packages; B 26 (22 new names); C 61 (55 new names).
- Binary size of A: estimated +30 to 80 KB on `published_binary_bytes` (under 0.2 % of 46.2 MB,
  inside the lane's 1 % band); not built.
- Cost on a traced request: one `Arc` clone and one `try_send` on the listener thread; the
  mapping runs on the exporter's thread. Untraced runs and traced runs without `[observe]`: none.
- OTLP JSON per span, estimated about 600 bytes (eight attributes); a batch at most 64 traces of at
  most 256 spans, about 9.8 MB, under the common default request limit of collectors (20 MiB,
  inferred).

## Scope

Every line reference is read at 9a5d8cf6 (`wave/60`, `story:request-span-tree` merged with its
adversary round). **Cited**: read in the tree. **Inferred**: a reading that could be wrong.

### Environment

- `crates/spindle-capability/src/environment.rs`: `Environment` (`:100-128`) gains
  `observe: Option<Observe>` with `otlp_traces: Option<String>`, `deny_unknown_fields`; the doc
  example beside `[egress]` (`:86-96`); `EnvironmentError` gains two variants beside `EgressCall`
  and `EgressMethod` (`:292-305`); a check beside `check_egress` (`:361-376`); the used-call test
  (`:440-442`) counts `otlp_traces`; tests in `mod tests` (`:616`). Cited.

### Ingress

- `crates/spindle-ingress/src/observe.rs`: `Ring.traces` (`:692-695`) holds `Arc<Value>`;
  `Recorder` (`:752-757`) carries the export queue's sending end beside `model`; `Recorder::trace`
  (`:816-828`) answers the shared value; `Recorder::record` (`:889-1004`) hands the inserted trace
  over after the ring's closure returns; the ring counts `sent`, `failed`, `dropped`, read into
  `Traffic` (`:725-745`, `traffic` `:1111`); `TraceExports` (inferred name) with `batch` and
  `counted`. Cited.
- `crates/spindle-ingress/src/surface.rs`: `exporting_traces` beside `tracing` (`:1839-1850`).
  Cited.
- `crates/spindle-ingress/src/observe/metrics.rs`: `FAMILIES` (`:81`) 32 to 33, the family after
  `spindle_metrics_series_mode` (`:392-404`), written after it (`:985-998`); `KEPT_LABELS`
  (`:1464-1494`) gains `exported`; the `32 families` comment (`:1387`). Cited.
- `crates/spindle-ingress/src/observe/traces.rs`: not changed; `trace` (`:135-204`) already
  returns the id and the value. Cited.

### CLI

- `crates/spindle-cli/src/otlp.rs` (new): the mapping of D3 and D4 from `spindle-trace/1` JSON,
  the thread of D5 (stop flag, pause, batch of 64), the stderr lines of D6; `mod otlp;` in
  `main.rs` beside `mod egress;` (`:10`). Inferred.
- `crates/spindle-cli/src/calls.rs`: `Call::name`, one accessor (the field `:85`); `post`
  (`:386-410`) unchanged. Cited.
- `crates/spindle-cli/src/main.rs`: the call `otlp_traces` names is resolved with `Call::new`
  beside the egress plan (`:1188-1195`), before anything listens, and passed into `Serving`
  (`:1240-1262`, the struct `:830-842`). Cited.
- `crates/spindle-cli/src/serve.rs`: `Serving` (`:130-133`) gains the resolved call; after
  `surface.tracing` (`:535-539`) the surface exports where both are given, else the D2 line; the
  exporter starts beside the egress (`:673-677`) and halts at step 2 of the end order
  (`:933-948`). Cited.
- `crates/spindle-cli/src/cli.rs`: the `--observe-traces` help (`:713-722`) adds one sentence on
  `[observe] otlp_traces`; no new flag. Cited.

### Specification and fixtures

- `ess/domains/observe.yaml`: `MetricLabel`'s summary (`:794-821`) lists `exported` among the
  labels whose values Spindle defines (`:815-818`), and its sentence "The 32 families specified
  with the vocabulary (`story:observe-label-vocabulary`) keep their own labels" (`:812-813`) names
  the 33rd: "The 32 families specified with the vocabulary ... and
  `spindle_trace_exports_total` keep their own labels"; the same sentence in
  `docs/design/observe.md` (`:371-372`) and the comment `32 families` at `metrics.rs:1387` change
  with it. No type changes. Regenerated by `task generate:observe`: `ess/generated/jsonschema`,
  `crates/spindle-observe-api`, `ui/src/api/generated` (descriptions and digests only; inferred
  from trace-nouns' measurement that any `spindle.observe` change rewrites every
  `spindle.observe.*` file). Cited.
- `ess/fixtures/observe/metrics/families.json`: the 33rd family. Cited.

### Tests

- `crates/spindle-cli/tests/spindle-cli/otlp_export.rs` (new) and one `mod` line in `main.rs`
  (`:129`). Inferred (module).
- `crates/spindle-cli/tests/fixtures/otlp/rally-open-match.json` (new): the committed OTLP/JSON
  example of the rally trace fixture, written by `otlp::tests::the_fixture_maps_span_by_span` under
  `SPINDLE_RECORD=1` and checked byte for byte otherwise. Inferred (path).

### Documents

- `docs/design/observe.md`: § 7 "Export (later)" (`:273-276`) says traces are exported over
  OTLP/HTTP JSON from a served run; § 9 (`:312-316`) marks this step done; § 10's trace bullet
  (`:187-237`) gains the export, D2-D6; the label list (`:371-376`) gains `exported`. Cited.
- `website/docs/concepts/observe.md` (§ "A request's trace", `:191-`): export, the mapping table,
  the family. `website/docs/concepts/environment-and-admission.md` (beside "Published events
  posted to a webhook", `:168-229`): the `[observe]` table. `website/docs/reference/cli.md`
  regenerated (`task docs-generate`). Cited.
- `README.md` (`:189-195`): one sentence on export. Cited.
- `AGENTS.md`: the `spindle-capability` row (`:24`, `[observe]`), `spindle-ingress` (`:38`, the
  hand-off and the family), `spindle-cli` (`:40`, `src/otlp.rs`). Cited.
- `CHANGELOG.md`: one entry under `## [Unreleased]` (`:7`), `### Added` (`:9`). Cited.

## Would collide with

Shared everywhere: `CHANGELOG.md`, `AGENTS.md`, `kpi/baseline/test.json` and
`crates/spindle-cli/tests/spindle-cli/main.rs`. By name:

- `story:request-span-tree` (active, on `wave/60`): every file of this story's ingress part and
  `serve.rs`, `cli.rs`, `main.rs`. This story branches from `main` once `wave/60` is merged there,
  or from `wave/60`; not in the same wave.
- `story:settle-error-keeps-report`, `story:spindle-spec-cites-source-by-symbol`,
  `story:telemetry-frame-capacity` (drafts): `ess/domains/observe.yaml` and the regenerated files.
  Not in the same wave.
- `story:kubernetes-render`, `story:kubernetes-scrape-marks` (drafts): `cli.rs`, `main.rs`.
- `story:seed-step-prints-its-escalations` (draft): `serve.rs`.
- `story:trace-crosses-processes` (draft): it follows this story and shares no file with it at
  9a5d8cf6 (its scope names `observe/traces.rs`, which this story does not change). Starting the
  exporter under `run --component` is its to take (Not in this story).
- `story:console-span-waterfall` (draft): reads the trace route; no shared write.

No open story changes `crates/spindle-capability/src/environment.rs` or `calls.rs`;
`story:wasi-externals-over-http` (draft) cites `calls.rs` as its model and lands on a WASI crate.

## Not in this story

- OTLP/HTTP protobuf, OTLP/gRPC, compression, keep-alive connections (each post on its own
  connection, as `Call` sends).
- Retrying a failed batch, reading `partialSuccess` or `Retry-After` from the collector's answer.
- Export from `run --component`. No story claims it yet: `story:trace-crosses-processes` does not
  lift `--component`'s refusal of `--observe-traces` in its body today, though its outcome leaves
  joining the processes' spans to the OTLP collector (`trace-crosses-processes.md:41`), which needs
  each component process to export. That story is to take it in its own refresh and plan critics:
  a `depends_on story:otlp-trace-export` edge, and a scope line for starting this story's exporter
  under `run --component` (`component.rs` and `main.rs`'s `--component` arm), with D3's resource
  per component and D4's first-span key reused unchanged. The coordinator records this as a note
  on that draft.
- Export from `--front` or `deploy`'s control process: neither holds a recorder that traces.
- HTTP semantic-convention attributes on the root (method, route, status) from the request's
  record; span events, links, sampling.
- Metrics or logs over OTLP (§ 7's "an OTLP exporter ... fed from the same samples" for metrics).
- The OpenTelemetry SDK or any new crate (D1 C, the operator's if wanted).

## Confidence

- High: the trace already holds W3C ids and microsecond times, and `Call::post` sends JSON with
  the verified TLS, loopback rule and secret an outbound call needs (cited).
- High: D1 A adds no package; B and C add 26 and 61 (measured by offline resolution, not built).
- Medium: OTLP/HTTP JSON collectors accept the body D3 writes, ints as strings and enums as
  integers (from the OTLP specification's JSON rules). No collector runs in the tests: the
  envelope's field names are pinned by the committed example and the named-field assertions of
  `the_fixture_maps_span_by_span`, and the served cases check every span against the trace route.
- Medium: each served case under 5 s (inferred from `request_spans` starting rally under 1 s).
- Low: the binary grows under 0.2 % with A (estimated, not built).

## Delivered

Wave 61, unit U1, merged into wave/61 at feb739732 (unit 501ceeb61, adversary cases 665bbe36a merged at 0c0573121, round 2 f184f6c77). A served `run --observe --observe-traces` whose environment names an `[http.<name>]` call in `[observe] otlp_traces` exports every trace it records as OTLP/HTTP with JSON encoding, from one exporter thread per run, at most 64 traces per post: W3C ids unchanged, times as Unix nanoseconds, one resource per component, the label fields as `spindle.*` attributes, `failed` as an error status and `dropped_spans` on the first span. The listener hands each trace off with a send that never waits; a full queue (as long as `--observe-requests`) drops the trace, a failed post drops its traces and pauses 100 ms, doubling, reset by a success. `spindle_trace_exports_total{exported}` counts each trace `sent`, `failed` or `dropped`, the 33rd family. One stderr line says when the export starts failing, naming the call and never its URL, and one when it succeeds again. No crate is added: `build.lock.packages` 336 and `build.lock.duplicates` 14 unchanged. The runtime KPI lane is unchanged: rally 109,581 allocations, 437 store calls, 21 host turns.

The adversary found two defects, both fixed in round 2: a TLS failure line named the call's host and the certificate's names (F1, the line now names the failure's kind only); `method = "post"` passed the check and was sent as written, which a collector reads as an unknown method (F2, every `[http.<name>]` call now sends its method in uppercase, which also fixes `[egress]` calls). Round 2 also keeps a trace unshared when no exporter is attached, so a traced run without export makes no extra allocation (F3), and the unreachable-receiver case holds its port with a socket that is bound and not listening (F4). The adversary's cases kill three mutants the unit's own suite missed: no pause doubling, no reset after a success, a batch of 65.

Changed from the plan, during the wave:

- The family count in `observe.yaml` and the design document reads "The 33 families", which `observe::the_model_counts_the_families_it_specifies` reads from the text.
- The sent, failed and dropped counts are atomics beside the request ring, so a drop on the listener thread takes no lock.
- The "not exported" line is printed where the call is resolved (`main.rs`).
- `crates/spindle-kernel/tests/spindle-kernel/adversary_environment.rs` sets the new `observe` field; `crates/spindle-cli/Cargo.toml` turns on the `net` feature of the existing `rustix` dev-dependency.
- The workspace test count rose from 2950 to 2977 (2980 with wave 60's gate fix merged from `main`).
