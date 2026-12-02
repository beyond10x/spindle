---
title: Observe
sidebar_position: 6
description: What a running Spindle instance counts without the specification saying anything about metrics, the observe API contract and the observe UI.
lede: Every effect of an instance passes through the runtime, so the runtime counts it, and the counters are derived from the specification like capabilities.
source: crates/spindle-telemetry/src/lib.rs, crates/spindle-telemetry/src/frame.rs, crates/spindle-control/src/collect.rs, crates/spindle-ingress/src/observe.rs, crates/spindle-ingress/src/observe/metrics.rs, crates/spindle-target/src/process.rs, crates/spindle-qemu/src/lib.rs, crates/spindle-firecracker/src/lib.rs, crates/spindle-telemetry/tests, crates/spindle-target/src/sample.rs, crates/spindle-target/tests/spindle-target/sampling.rs, ess/domains/observe.yaml, Taskfile.yml, ui/, docs/design/observe.md
---

## Counters

`spindle-telemetry` counts what an instance does:

| Recorder | Records |
|---|---|
| the kernel's caller | each command's outcome and duration |
| a counting store | each committed row, its bytes and its events |
| the channel endpoints | each envelope sent, delivered, redelivered or dropped |
| the timer | each tick fired, late or dropped |

Recording is one atomic increment: no lock and no allocation on the command path.

The **catalogue** of counters for one component is derived from the compiled specification:

| Counter | One per |
|---|---|
| `command.<Command>.<outcome>` | outcome of each command the component accepts |
| `command.<Command>.failed.<kind>` | way the kernel can fail to execute it |
| `command.<Command>.duration_us` (histogram) | command it accepts |
| `event.<Event>.appended` | event it publishes or its commands emit |
| `binding.<binding>.<sent, redelivered, dropped>` | event binding whose event it publishes |
| `binding.<binding>.<delivered, dropped>` | event binding whose command it accepts |
| `timer.<binding>.<fired, late, dropped>` | periodic binding whose command it accepts |
| `store.rows_written`, `store.bytes_written` | component owning an entity |

Names use the ESS handles as written, so a name in the catalogue is the name in the specification.
`b10x-spindle metrics <spec> --component <name>` prints the catalogue, and `b10x-spindle play`
prints the table's non-zero counters under the grid
([getting started](/docs/getting-started#see-what-it-counts)).

## A served run's metrics and request log

`b10x-spindle run --observe` answers `GET /__spindle/metrics` in the Prometheus text format and
`GET /__spindle/requests` with the last 256 request records, newest first.
`GET /__spindle/metrics/families` lists the same families `GET /__spindle/metrics` exposes, as
JSON, each with its kind, labels, level, unit and summary, so a reader can build its queries from
it; the route answers `GET` only.
[`--observe-requests`](../reference/cli.md#run--observe-requests) sets how many request records it
keeps, from 1 to 10000.

Each process of a split run answers the same four routes for the component it runs:
`b10x-spindle run --component <name> --observe`, with `--observe-requests` and `--observe-series`
meaning what they mean on a served run. A component reached over the network answers them on its
ingress, behind the ingress's guard: the token of the setting `ingress_token` and a `Host` of
`127.0.0.1:<port>` or `localhost:<port>`, and the proxy's secret where the ingress trusts a front's
caller. A component reached in process only has no ingress, so it answers them on
[`--observe-listen <ADDR>`](../reference/cli.md#run--observe-listen), a loopback address guarded
the same way, by the same setting; that listener routes no command and no view.

Each family counts what this process ran: its own component's commands, bindings, stores and
requests, and the external causes it answered. So `spindle_commands_total` summed over the
processes of a split run is what one process reports after the same commands. The topology holds
the domains the component owns, with their commands, views, events and external causes, and the
bindings that carry one of its events or invoke one of its commands; no node of another
component's domain. A scrape waits until every link is up, and is answered on the thread that runs
the component's commands, so it waits behind a command or an external call.

A scrape writes a series only once something was counted in it, and keeps writing it after that.
So a model of hundreds of commands that has run none writes two series, `spindle_resets_total`
and `spindle_metrics_series_mode`, and one `spindle_admission_duration_seconds` series per
component:

| Family | Written from |
|---|---|
| `spindle_commands_total`, `spindle_command_failures_total`, `spindle_command_duration_seconds` | the first command of that name counted with that outcome or failure |
| `spindle_command_decision_duration_seconds` | the first command of that name decided |
| `spindle_store_read_duration_seconds`, `spindle_store_append_duration_seconds` | the first load or scan of that entity, the first write of it landed, or the first event of that type appended by a write without a row |
| `spindle_view_reads_total`, `spindle_view_read_duration_seconds`, `spindle_view_rows_returned_total` | the first read of that view, answered or refused; the rows from the first answered read that returned a row |
| `spindle_events_appended_total` | the first event of that type appended |
| `spindle_bindings_total`, `spindle_binding_retries_total`, `spindle_timer_ticks_total` | the first envelope, retry or tick of that binding |
| `spindle_binding_delivery_duration_seconds`, `spindle_timer_tick_lag_seconds` | the first timed delivery or tick of that binding |
| `spindle_external_answer_duration_seconds` | the first answer to that cause by that source |
| `spindle_store_rows_written_total`, `spindle_store_bytes_written_total` | the component's first write |
| `spindle_entity_rows` | the first scrape that finds the entity holding a row; it stays, at 0, after a reset |
| `spindle_outbox_envelopes`, `spindle_outbox_oldest_age_seconds`, `spindle_binding_unacknowledged_envelopes`, `spindle_timer_pending_ticks` | the first scrape that finds the series above 0; it stays, at 0, once nothing waits |
| `spindle_http_requests_total`, `spindle_http_request_duration_seconds`, `spindle_external_causes_total` | the first request or cause counted with those labels |
| `spindle_bound_refusals_total` | the first refused bound command a request record listed with that binding, command and refusal |
| `spindle_metrics_scrape_duration_seconds` | the second scrape; it reports how long the scrape before it took |
| `spindle_resets_total`, `spindle_metrics_series_mode` | the first scrape |
| `spindle_admission_duration_seconds` | the first scrape, one gauge per component admitted, labelled `component`: how long that component's admission took when the run started, in whole microseconds rounded up; a component process (`run --component`) writes one, its own component's. It does not move after the start |
| `spindle_seed_commands_total` | the first scrape of a run given a [seed](environment-and-admission.md#a-seed-submitted-at-start), each of `sent`, `applied`, `already_there` and `refused`; a run without one never writes it |
| `spindle_trace_exports_total` | the first trace [exported over OTLP](#exporting-traces-over-otlp) counted `sent`, `failed` or `dropped`; a run that exports none never writes it |

`spindle_http_request_duration_seconds` is labelled by `method` and `route`, the route template,
so a slow route shows in its own series, and by the `domain`, `kind` and `name` of the command or
view the request routed to, so ingress time splits by operation as the histograms below do. An
unrouted request has an empty `route`, `domain`, `kind` and `name`; a request to the console has
the `kind` `console` and an empty `domain` and `name`.

`spindle_command_duration_seconds` times the whole command. Three histograms take it apart, each
labelled with the label vocabulary: `component`, `domain`, `kind` and `name`, the qualified name
of what `kind` names; an external cause is named as the topology names it, by its command and
outcome, `<command>/<outcome>`.

| Family | Level | Labels | One sample per |
|---|---|---|---|
| `spindle_command_decision_duration_seconds` | `command` | `component`, `domain`, `kind` (`command`), `name` | command decided: its guards, outcome selection and effects, with the time the stores it read and wrote took during the call left out |
| `spindle_store_read_duration_seconds` | `store` | `component`, `domain`, `kind` (`entity`), `name` | load or scan of an entity by the component's store |
| `spindle_store_append_duration_seconds` | `store` | `component`, `domain`, `kind` (`entity` or `event`), `name` | write the component's store landed, a group's time shared between its writes; `kind` is `event` for each event of a write without a row |

Three more histograms time what happens between commands, labelled the same way. A binding's
`domain` is the domain of the command it invokes, and its `name` is its binding id.

| Family | Level | Labels | One sample per |
|---|---|---|---|
| `spindle_binding_delivery_duration_seconds` | `binding` | `component`, `domain`, `kind` (`binding`), `name` | envelope of an event binding, on the component that accepts its command: from the sender's instant in the envelope to the command having run. An envelope without one, from a peer of an older release, or with one earlier than the receiving run's start, is delivered and counted but not timed; one later than the receiver's clock counts as 0 |
| `spindle_timer_tick_lag_seconds` | `timer` | `component`, `domain`, `kind` (`binding`), `name` | tick of a periodic binding: from its deadline to its command starting, on the run's clock |
| `spindle_external_answer_duration_seconds` | `external` | `component`, `domain`, `kind` (`external`), `name` (the cause, `<command>/<outcome>`), `source` | external cause a served command asked about: how long the run took to answer it, an HTTP call included, by the cause, as the topology names it, and what answered it, as `spindle_external_causes_total` counts it |

Each view read is counted and timed on the component that owns the view's source, labelled
`component`, `domain`, `kind` (`view`) and `name`, the view's qualified name. A read is refused
when the view is found and the read then fails: a parameter the run refuses (one the view does
not declare, a required one left out, or one not of its type), a construct the run does not read,
or a store that could not be read. A read of a view the run does not have is not counted, and
neither is a request whose query value does not parse: the route answers it 400 before the run
reads the view. The reads the run makes for itself, such as the frame `play` draws on each tick,
are not counted either.

| Family | Level | Kind, unit | Counts |
|---|---|---|---|
| `spindle_view_reads_total` | `view` | counter, `none` | reads, by `result`: `answered` or `refused` |
| `spindle_view_read_duration_seconds` | `view` | histogram, `seconds` | how long each read took, answered or refused |
| `spindle_view_rows_returned_total` | `view` | counter, `rows` | the rows each answered read returned as the run read them: a page's rows, not its total; a one-row read adds 1 when found and 0 when absent; a route answering in the `single` form adds every row it read, though it answers the first |

Four gauges at level `queue` show what waits. The scrape reads them from what the run last left
after a command, a delivery or a tick, so it never waits for the run; the ages and the pending
ticks are read against the run's clock at the scrape.

| Family | Labels | Unit | Value |
|---|---|---|---|
| `spindle_outbox_envelopes` | `component` | `envelopes` | envelopes of event bindings the component staged and has not sent: held until the state that produced them is stored, or waiting for another attempt |
| `spindle_outbox_oldest_age_seconds` | `component` | `seconds` | how long the oldest of them has waited, 0 when none waits; envelopes sent and not acknowledged do not count |
| `spindle_binding_unacknowledged_envelopes` | `component` (the sender), `domain`, `kind` (`binding`), `name` | `envelopes` | envelopes of an `at_least_once` binding sent and not yet acknowledged |
| `spindle_timer_pending_ticks` | `component` (the one that accepts its command), `domain`, `kind` (`binding`), `name` | `ticks` | 1 while a periodic binding's deadline has passed and its tick has not run, else 0 |

A run in one process stages, sends and acknowledges an envelope within the call that published
it, so between calls these gauges are mostly 0: what waits builds up between processes. The
control process of `deploy` writes them too, for each running instance, from what the instance's
last telemetry frame says waits in it (see below). A served run on the system clock starts its
periodic bindings, so `spindle_timer_pending_ticks` reads 1 between a deadline and the turn that
runs its tick.

[`--observe-series`](../reference/cli.md#run--observe-series) sets how a scrape writes the labels
whose values come from the specification: `route`, `operation`, `command`, `outcome`, `event`,
`binding`, `entity`, `domain` and `name`, and the `refusal` of a bound command where it names an
outcome the specification declares. The scrape names the mode in `spindle_metrics_series_mode{mode}`, at 1.

| Mode | Series a scrape writes |
|---|---|
| `per-command`, the default | one for each value counted, so the series grow with the specification: a generated model whose commands were each answered once writes about 33 sample lines per command |
| `aggregated` | each of those labels empty, and the series that then share every label summed. The number of series does not grow with the number of commands or outcomes, nor with the events, bindings, entities or views the specification declares. It is bounded by the labels kept: a request's method, kind, class and status class, a failure kind, what a binding carried, retried or timed, a cause's source, a seed entry's count, the kernel's error kind of a rejected bound command, a view read's result, and `component`, which keeps one value per declared component. Generated models of 30 and of 300 commands, each answered once, write the same series |

The mode changes the scrape only. The request log and the topology keep every route and operation,
in either mode.

| Request log field | Holds | At most |
|---|---|---|
| `path` | the route template the request resolved to, `/loans/{id}` for a request to `/loans/abc-123`. Of a request no route serves, the first segment, `/loans/…` | 2,048 bytes |
| `reason` | the refusal text, with every value and every map key, struct member or input field name the caller sent written `…`. A refused field is named with the type it expected | 512 bytes |
| `query` | the query string of a console request (`/api/model`, `/api/events`, `/api/history`, `/api/reset`): `after` with the cursor only where the read was answered, `limit` with its value only where it is digits, every other name and value written `…` | 2,048 bytes |

A longer field is cut with `…`. So the log holds no identifier a caller put in a path, and the
record of a refused request holds its method, its path and the names of its route, and under
1 KiB besides, whatever its body held. A poller's cursor is in the log, and no other value it
sent.

The `reason` of each binding listed under `unmet` is bounded the same way: it gives the binding,
the input and the type it expected, and not the value the event carried.

Under `refused_bound`, a record lists each command an event binding invoked on the way that was
refused. An entry gives the binding, the component, the command, `caused_by` (the command whose
event the binding carried), how many attempts ran, and why: the refusing `outcome` and the `error`
it declares, or, where the kernel rejected the command, its error `kind` (`broken_invariant`,
`invalid_input` and the rest). An entry holds no value of the error's fields. A refused command
wrote nothing, except one whose store could not say whether its commit landed: its entry has
`kind: "store"` and `"committed": "unknown"`, and the command may have been written.
`GET /api/events` lists only the events the run committed, so a refused command shows there by its
absence alone, except one marked `"committed": "unknown"`, whose events are listed where its commit
landed. `spindle_bound_refusals_total{binding, command, refusal}`
counts the entries, `refusal` being the outcome or the kind. A command a timer fired, and one
refused in another process of a run split over processes, is in no record.

### A request's trace

With `--observe-traces` beside `--observe`, every request the log records keeps one span tree, a
`spindle.observe.Trace` in the format `spindle-trace/1`. Its record names it as `trace_id`, 32
hexadecimal digits, and `GET /__spindle/traces/<trace_id>` answers it while the record is in the
ring. Once `--observe-requests` drops the record, the route answers `404`. Any method but `GET`
answers `405`.

| Span | One per | Under |
|---|---|---|
| `ingress` | request: the record's own `at` and `duration_us` | nothing: the root |
| `command` | command the host ran for the request, from its call of the kernel to its return, store time included: the interval of the `spindle_command_duration_seconds` sample | the root, or the binding that invoked it |
| `store` | load, scan or write that landed a `spindle_store_read_duration_seconds` or `spindle_store_append_duration_seconds` sample | its command |
| `view` | view read of a view request | the root |
| `binding` | envelope delivered in this process, from the flush that sent it to its command having run, holding one command span per attempt | the command whose run sent it |
| `external` | external cause a command asked, with `source` | its command |

Every span is timed on the monotonic clock from the instant the request's head was read, so a
span lies within its parent. A binding span starts once its parent ended, as an event is delivered
after the command that published it committed. A console request, a reset or a dead-letter replay
among them, and an unrouted one are their ingress span alone. A store span names the component
whose store the sample landed on: an event's append names the component whose command emitted
it. A trace keeps its first 256 spans, its root among them, and `dropped_spans` counts the rest. A
thread that answers no traced request collects nothing.

Without the flag no span is collected, no record carries `trace_id`, and the route answers `404`.
`run --component` and `run --front` refuse the flag.

#### Exporting traces over OTLP

Where the environment's `[observe]` table names an `[http.<name>]` call as `otlp_traces`
([the environment](/docs/concepts/environment-and-admission#traces-exported-over-otlp)), a run
given `--observe-traces` also sends every trace it records to that call as OTLP/HTTP with JSON
encoding: one `ExportTraceServiceRequest` per post, `Content-Type: application/json`, from a
thread of its own. Each exported span is the span the trace route answers for the same id:

| OTLP | From the span |
|---|---|
| `traceId`, `spanId`, `parentSpanId` | the trace's ids unchanged; the root has no `parentSpanId` |
| `startTimeUnixNano`, `endTimeUnixNano` | `start_us * 1000` and `(start_us + duration_us) * 1000`, decimal strings |
| `name` | the level, then the access of a store span, then the span's name: `ingress rally.table.OpenMatch`, `store append rally.table.BallMoved`, `binding west-watches`; a console root `ingress console`, an unrouted one `ingress` |
| `kind` | `2` (server) for `ingress`, `5` (consumer) for `binding`, `3` (client) for an `external` span a call answered, `1` (internal) for the rest |
| `status` | `{"code": 2}` (error) for `failed`; `{"code": 0}` (unset) for `ok` and `refused`, a refusal being the model's answer |
| `attributes` | `spindle.level`, `spindle.kind`, `spindle.name`, `spindle.domain`, `spindle.component`, `spindle.access`, `spindle.source` and `spindle.result`, each where the span has it; `spindle.dropped_spans` on the first span of a cut trace |
| resource | one per component: `service.name` the component, the system's name for a span with none, `service.namespace` the system's name, `telemetry.sdk.name` `b10x-spindle` |

A request never waits for the export: its trace is handed to a queue as long as
`--observe-requests`, and a trace that finds the queue full is dropped. The thread posts at most 64
traces at once. A post that fails (no connection, a timeout, any status but `2xx`) drops its
traces, and the next post waits a pause that doubles from 100 ms up to the call's
`backoff_cap_ms`. `spindle_trace_exports_total{exported}` counts each trace `sent`, `failed` or
`dropped`, and the run prints one line when the export starts failing, naming the call and never
its URL, and one when it succeeds again. A collector that is down or stalled changes no answer, no
record and no trace the run serves. Without `--observe-traces` the run prints
`[observe] otlp_traces is not exported: run --observe-traces` and exports nothing.

## A served run's seed, readiness and liveness

Every served `run` answers three routes of its own, and two aliases of them, with or without
`--observe`, so a container healthcheck or an orchestrator's probes need no view row:

| Route | Answers |
|---|---|
| `GET /__spindle/seed` | the state of the run's [seed](environment-and-admission.md#a-seed-submitted-at-start), `{"state": "none"}` on a run without one; otherwise `{"state", "entries", "left", "sent", "applied", "already_there", "refused", "rejected"}`, `state` being `running` or `ended` |
| `GET /__spindle/ready` | `200` where the run has no seed or its seed has ended, no signal has arrived, the run is not standing by and, under `run --component`, every link to its peers is up; `503` otherwise. The body is `{"ready", "seed", "stopping"}`, `seed` being the `state` above, with `"standby": true` added while the run stands by for another process's lease of a PostgreSQL store ([several processes on one store](environment-and-admission.md#several-processes-on-one-store)), and `"linking": true` while a `run --component` waits for its links |
| `GET /__spindle/live` | `200` while the run's thread answers a request it took, however long that takes (a reset seeding again, a delivery retried), or has asked for one within the last 60 s; `503` once it holds none and has asked for none for 60 s. The body is `{"live", "idle_ms", "bound_ms"}`, `idle_ms` counting from its last ask |
| `GET /livez` | the same answer as `GET /__spindle/live`, at the path a platform's liveness probe asks |
| `GET /readyz` | the same answer as `GET /__spindle/ready`, at the path a platform's readiness probe asks |

```console
$ curl -s http://127.0.0.1:8080/__spindle/seed
{"already_there":0,"applied":1,"entries":3,"left":2,"refused":0,"rejected":0,"sent":1,"state":"running"}
```

The counts are those of the seed run under way, as the seed's end line prints them, not summed
over resets as `spindle_seed_commands_total` is. The seed reads `ended` only once the last entry's
command has returned, so a probe that reads `200` reads every view holding what that entry wrote. A
declared refusal among the entries leaves the run ready; a rejected one stops the run with exit 1.
On a `--state` whose `seed.json` records every entry done, the seed reads `ended` from the first
request. A `POST /api/reset` with no world reads `running` and `503` from before it empties the
stores until its seed run ends, with that run's counts.

All of them are answered by the listener's own threads, never waiting for a command, a seed entry
or an external call. `/livez` and `/readyz` are the one segment each: `/livez/`, `/livez/x` and
`/LIVEZ` are not aliases. They answer `GET` only, `405` otherwise, are neither recorded nor counted,
and a binding that serves a route at either path is refused before listening, as one under
`/__spindle/` is. On a run with `--trusted-caller-header` the probes, `/__spindle/live`,
`/__spindle/ready`, `/livez` and `/readyz`, answer without the proxy's secret, off loopback too,
so a Kubernetes `httpGet` probe needs no header, whose value a pod spec would hold in plain text;
`/__spindle/seed`, which carries the seed's counts, requires the secret, as every other
`/__spindle/` route does. On a `--caller-token` run the probes and the seed answer without a
token. On a run serving TLS an `httpGet` probe sets `scheme: HTTPS`; with `--tls-client-ca` an
`httpGet` probe cannot connect at all, on any of these paths, since it presents no client
certificate, and the probes are `tcpSocket` probes
([serving TLS](capabilities.md#serving-ingressnetwork-over-http)). The answers are declared by `spindle.observe.SeedState`,
`spindle.observe.Readiness` and `spindle.observe.Liveness` in `ess/domains/observe.yaml`.

### Draining on SIGTERM

When SIGTERM or SIGINT arrives, `GET /__spindle/ready` answers `503` at once, even while a command
holds the run, and every request that arrives from then on is answered `503` at once; the three
routes above still answer. The command under way finishes. A `GET /api/events` or
`GET /api/history` under way beside it that completes is answered normally; one still waiting for
the store, for its feed or its turn, is cut off and answered `503`, so no such wait holds the exit.
The requests already waiting are then
answered with their outcomes, in arrival order, for up to
[`--drain`](../reference/cli.md#run--drain) seconds, 20 by default, counted from when the command
under way finished; one taken within that bound finishes even past it. A `POST /api/reset` taken
in the drain is answered `503` and empties nothing. A bound too large for the clock sets no
deadline: the drain ends once no request is waiting. Each request still waiting
once the bound has passed is answered `503`, every answer is written, and the run exits 143 for
SIGTERM or 130 for SIGINT. `--drain 0` answers none of the waiting requests. The run exits within
the drain bound, counted only while requests wait, the longest `timeout_ms` of an `[egress]` call
(a post under way finishes) and 5 s of the signal. So a rolling restart fails no request already
accepted, provided the orchestrator's grace period covers the external call under way and that
bound.

## Resources

A launcher samples from `/proc` what an instance costs the host: CPU seconds (user and system
time) and resident memory, and its share of the vCPUs and memory the instance asked for. A process
instance without a limit reports no quota.

## Telemetry

An instance that starts the `spindle-telemetry` sender sends one `spindle-telemetry/1` frame every
sample period (1 s by default) to the endpoint its launcher gives it in `SPINDLE_TELEMETRY`:

| Target | Endpoint |
|---|---|
| process | `unix:<path>`, a Unix socket the caller listens on (`ProcessLauncher::with_telemetry`) |
| QEMU microVM | `vsock:2:<port>`, a host vsock port; each guest gets a `vhost-vsock-device` (`QemuLauncher::with_telemetry`) |
| Firecracker | `vsock:2:<port>`, forwarded by Firecracker to the Unix socket `vsock.sock_<port>` in the instance directory (`Firecracker::with_telemetry`) |

A frame is one line of JSON with the shape of `spindle.observe.Sample`: the instance id, a
sequence number, the cumulative counters and histogram buckets, the last answers and the
instance's own readings. The readings are CPU seconds and memory in use, from `/proc/self` for a
process and from `/proc/stat` and `/proc/meminfo` inside a guest. Counters are cumulative, so a
lost frame loses no count.

A frame carries an optional field only where the launcher says its collector reads it:
`SPINDLE_TELEMETRY_READS`, beside `SPINDLE_TELEMETRY`, lists such fields comma-separated, and the
process launcher and the QEMU guest's init set it to `queues`. An instance ignores a word it does
not know. With `queues`, a component process (`run --component`, `play --component`) adds what
waits in it, read on its own clock: its outbox's envelopes and the oldest one's age, and per
binding its unacknowledged envelopes and pending ticks, each listed from the first frame that
finds it above 0, the age on its own, as a served run writes each series. A collector of an older
release is never sent the field, a newer one reads an older instance's frames without it, and the
reading ignores a key it does not know, so a key a later release adds to it does not end the
connection.

The sender runs on its own thread. With no collector, or a slow one, it drops frames and reports
the number dropped in the next frame it delivers. A command does not wait for it. A frame counts as
sent once it is written to the socket, which does not prove a collector read it.

A frame is at most 1 MiB of JSON (`FRAME_LIMIT`), and a frame carries at most 16 answers. One
frame holds a catalogue of 720 histograms and 3,500 counters with names of up to 64 bytes. The sender
drops a longer frame and counts it. A collector ends a connection that sends a longer line.

A Unix socket path must be UTF-8 and fit the platform's `sun_path` less its NUL: at most 107 bytes
on Linux and 103 on macOS. The launcher refuses any other.

## The observe API and UI

Spindle's own specification has a domain `spindle.observe` for the answers of the observe API:
the deployment, the counter catalogue, the sample and the state change. `ess` generates their JSON
Schema, Rust types (`crates/spindle-observe-api`) and TypeScript types (`ui/src/api/generated`).
`task check` fails when a committed projection differs from a fresh generation or a fixture answer
does not validate.

`ui/` is a Vue 3 app with a topology, an instance and a view screen. It is built and tested on
those fixture answers: `pnpm dev` in `ui/` serves it with the fixtures on `127.0.0.1:5173` and
prints the URL to open, with the development token `dev`.

## The control process

`b10x-spindle deploy` places and launches the instances of a `spindle-placement/1` document, each
on its target as `spindle.placement.PlaceInstance` decides. It collects the frames they send over a
Unix socket and keeps the last 15 minutes of samples per instance in memory. It bounds what one
connection can make it hold:

- It closes a connection that sends no complete frame within five send periods, or at most
  5 minutes.
- It runs one reader per instance and eight more, and closes any connection over that at once.
- It drops and counts a frame when the queue to its supervisor is full.

It serves the observe API and the UI on `127.0.0.1`. The UI is built into the binary at compile
time from `ui/dist`, so `deploy` runs from the binary alone. `task build` builds `ui/` before cargo.

```console
task build
target/release/b10x-spindle deploy examples/rally/ess --environment examples/environments/laptop-processes.toml --placement examples/placements/rally-processes.toml
```

It prints where it listens and the URL to open, with a random token. Every request needs that
token, as `?t=` or as a bearer credential, and a `Host` header of `127.0.0.1:<port>` or
`localhost:<port>`. Only `GET` is answered, on these routes:

| Route | Answers |
|---|---|
| `GET /api/deployment` | the components, bindings and instances with their state |
| `GET /api/stream` | one `sample` per instance per period, without its `queues`, and one `state` per state change |
| `GET /api/views/<component>/<view>` | the view's answer from the ingress of a running instance of a component reached over the network |
| `GET /__spindle/metrics` | the samples of every instance as Prometheus text: the families its telemetry carries, the four queue gauges of each running instance among them, each series with the instance's id as its last label, `placement`, at the counts of the instance's last sample |
| `GET /__spindle/metrics/families` | those families, each with its kind and labels, `placement` last |

SIGINT or SIGTERM stops every instance.

:::caution[Planned]
This build launches instances on `Process` targets only. QEMU and Firecracker targets are refused,
and the refusal message gives the target kind. See [status](/docs/status) and
[`docs/design/observe.md`](https://github.com/beyond10x/spindle/blob/main/docs/design/observe.md).
:::
