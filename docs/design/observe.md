# Spindle observe: every instance visible while it runs

Status: design, 2026-11-04. Extends [spindle.md](spindle.md) § 6 (runtime architecture) and § 7
(deploy). Planned as `epic:observe`.

## 1. The idea

Every effect of a spindle instance passes through the runtime: a command is executed by
`spindle-kernel`, an event is appended by its store, a binding is carried by `spindle-channel`, a
periodic binding is fired by `spindle-timer`, and the instance itself is started by a `Launcher`
within a resource request. So the runtime can count all of it without the specification saying a
word about metrics, and without the application doing anything.

`b10x-spindle deploy` becomes a long-running control process. While the three rally instances
run in their microVMs, it serves `http://127.0.0.1:<port>/` with the three components, the
bindings between them, and for each instance what it executes, sends, writes, and how much of its
CPU and memory quota it uses.

```
 spindle · rally · deployment d-7f3a · qemu-microvm · 00:02:41                  ● live
┌──────────────────────────┐   BallMoved 1.0/s    ┌──────────────────────────┐
│ rally-table              │ ───────────────────▶ │ rally-player-west        │
│ Running  vm qemu 1 vCPU  │ ◀─────────────────── │ Running  vm qemu 1 vCPU  │
│ cpu  ▇▁▁▁▁  4 % of 1     │ PaddleMoveRequested  │ cpu  ▁▁▁▁▁  1 % of 1     │
│ mem  ▇▇▁▁▁ 41 / 128 MiB  │        0.6/s         │ mem  ▇▁▁▁▁ 22 / 64 MiB   │
│ cmd  Tick 1.0/s ok 161   │                      │ cmd  ObserveBall 1.0/s   │
│      MovePaddle 1.2/s    │                      │ evt  BallSeen 161        │
│ evt  BallMoved 161       │   BallMoved 1.0/s    ├──────────────────────────┤
│ store 1.9 KiB/s  322 ev  │ ───────────────────▶ │ rally-player-east        │
│ timer Tick on time 161/0 │ ◀─────────────────── │ ...                      │
└──────────────────────────┘                      └──────────────────────────┘
 board (MatchState view)          recent events (rally-table)
 ┌────────────────┐               00:02:41.002 Tick → moved-east-up    BallMoved {x: 9, y: 4}
 │       ●        │               00:02:40.611 MovePaddle → west-up
 ││              ││               00:02:40.002 Tick → moved-east-up    BallMoved {x: 8, y: 3}
 └────────────────┘ west 2 · east 1
```

## 2. Where the numbers come from

| source | what it counts | where it is measured |
|---|---|---|
| kernel | commands by name and outcome (executed, refused by error, wrong state, invalid input, broken invariant, unsupported); execution time; decider questions | `spindle-kernel` around `execute` |
| store | events appended by name, rows written, bytes written, the log's size | the store port (memory, SQLite) |
| channel | envelopes sent, delivered, acknowledged, redelivered, dropped, per binding; bytes and frames per peer; acknowledgements pending | `spindle-channel` endpoint and transport |
| timer | ticks fired, late, dropped, overlapping, per periodic binding | `spindle-timer` |
| ingress | requests by command and answer | ingress adapters, when they exist |
| views | queries by view; for an eventual view, its lag in events | view projection |
| instance resources | CPU time, memory in use, disk written, against the instance's request | the launcher on the host (see § 4) and the guest |

**The catalogue is derived, like capabilities.** `spindle-capability` already derives what an
instance needs from the compiled IR; the same pass derives which counters exist: one per command
and outcome the component accepts, one per event it publishes, one per binding it sends or
receives, one per periodic binding. `b10x-spindle metrics <spec> --component <c>` prints it. A
counter that the IR does not name is a bug, and a counter the IR names but the runtime never
reports is visible as "never reported" instead of zero.

**Names** are stable and dotted: `command.<CommandName>.<outcome>`, `event.<EventName>.appended`,
`binding.<binding>.<sent|delivered|redelivered|dropped>`, `binding.<binding>.<attempted|exhausted>`
(an `on_failure: retry` binding, or an `on_refusal` one that retries some refusal, on the component that invokes it), `timer.<binding>.<fired|late|dropped>`,
`store.bytes_written`, `resource.cpu_seconds`, `resource.memory_bytes`. The ESS handles are used
as written (they implement `Display`), so a name in the UI is the name in the specification.
The duration histograms end in `.duration_us`: `command.<CommandName>.duration_us`, the whole
command; `command.<CommandName>.decision.duration_us`, its decision with the store's time left out
(`Record::Decided`); `store.<EntityName>.read.duration_us` and
`store.<EntityName>.append.duration_us`, each load or scan and each write landed of an entity the
component owns, and `event.<EventName>.append.duration_us`, each event appended by a write
without a row (`Record::Stored`, timed in `CountingStore`). Each view whose source entity the
component owns has `view.<ViewName>.<answered|refused>`, `view.<ViewName>.rows_returned` and the
histogram `view.<ViewName>.duration_us`, measured by the source `view` (`Record::Viewed`).
Each event binding whose command the component accepts has the histogram
`binding.<binding>.delivery.duration_us` (`Record::Delivered`, source `channel`), and each
periodic binding whose command it accepts `binding.<binding>.tick_lag_us` (`Record::TickLag`,
source `timer`).

## 3. Telemetry: from instance to control

- **A `Telemetry` port** in a new crate `spindle-telemetry`. Kernel, store, channel and timer get
  a sink; the default sink is a set of atomic counters and fixed-bucket histograms in the
  instance. Recording is a counter increment, never an allocation or a lock on the command path.
- **Samples, not events.** Every 1 s (configurable) the instance sends one
  `spindle-telemetry/1` frame: instance id, monotonic sequence, cumulative counters, histogram
  buckets, and the last N command answers (name, outcome, event names, payloads truncated to
  1 KiB). Cumulative counters make a lost frame harmless; the control process computes rates.
- **Optional fields only for a collector that reads them.** A frame is `deny_unknown_fields`, so
  a field an older control process does not know would end its connection. A launcher names the
  optional fields its collector reads in `SPINDLE_TELEMETRY_READS`, beside `SPINDLE_TELEMETRY`,
  comma-separated (`launch_variables` sets `queues`); the instance ignores a word it does not
  know and sends a field only where the list names it. `queues` is what waits in the instance,
  read on its own clock at the frame's instant (`story:deployed-queue-gauges`): its outbox's
  envelopes and the oldest one's age in microseconds, and per binding its unacknowledged
  envelopes and pending ticks, each entry listed from the first frame that finds it above 0, then
  in every frame, at 0 too, the oldest one's age on its own as a served run lists each series (an
  envelope staged at the frame's instant waits at an age of 0). The protocol stays
  `spindle-telemetry/1`: an older control process is never sent the field, a newer one reads an
  older instance's frames without it, and the reading, unlike the frame around it, ignores a key it
  does not know, so a key a later release adds to it does not end the connection.
- **Transport by target.** The instance writes to one endpoint given at launch as
  `SPINDLE_TELEMETRY`:

  | target | endpoint |
  |---|---|
  | process | a Unix socket owned by the control process |
  | QEMU microvm | `vhost-vsock-device` (`/dev/vhost-vsock` is usable without root on this host), guest CID per instance, host port fixed |
  | Firecracker | its vsock device, which appears on the host as a Unix socket |
  | Docker, Compose, Kubernetes (later) | TCP to the control process, or a sidecar |

  vsock connects guest to host only, which is the direction telemetry needs; it does not touch
  the VMs' shared network, so telemetry never competes with rally's bindings.
- **Back-pressure.** If the control process is gone or slow, the instance drops frames and counts
  the drops; it never blocks a command on telemetry. The sender waits at most one period to
  connect and one period to write a frame; a frame it could not write whole in that time is
  dropped. A frame counted as sent was written to the socket, which is not proof that the
  control process read it: a Unix socket takes writes into a connection the listener has not yet
  accepted, until its buffer is full. The sequence number and the cumulative counters let the
  control process see what it missed.
- **The collector is bounded too.** A frame is at most `FRAME_LIMIT` (1 MiB) of JSON, sized for
  16 answers and a catalogue of 720 histograms and 3,500 counters; the sender drops a longer one
  and the collector ends a connection that sends one, after reading at most one byte past the
  limit. A connection without a complete frame for five send periods (at least 5 s, at most
  5 minutes) is closed; at most one reader per instance and eight more run, and a connection over
  that is closed at accept; the queue to the supervisor is bounded, and a frame it has no room
  for is dropped and counted.
- **Endpoints are checked where they are given.** A Unix socket path must be UTF-8 and fit
  `sun_path` less its NUL (107 bytes on Linux, 103 on macOS); the launcher and the sender refuse
  any other by name instead of dropping every frame. QEMU guest context ids come from one count per process,
  `3 + ((pid - 1) << 10 | n)` for `n` below 1024, so no two guests on the host share one.

## 4. Resources against the quota

The request comes from placement (`spindle.placement.Instance.request`: vCPUs, memory, disk).
Two views are measured, because each misses something:

| measured | where | what it shows |
|---|---|---|
| host view | the launcher reads `/proc/<qemu or firecracker pid>/stat` and `status` (utime + stime, RSS) every sample | what the VM costs the host, including the VMM |
| guest view | the instance reads its own `/proc/stat`, `/proc/meminfo`, `/proc/self/io` and sends them in its frame | what the application uses inside its quota |

CPU % of quota = Δ cpu seconds / (Δ wall seconds × requested vCPUs). Memory % = in use / requested
MiB. For the `process` target the host view is the child's `/proc/<pid>`; it has no quota unless a
later launcher puts it in a cgroup, and the UI shows "no limit" instead of a percentage.

## 5. The control process

`b10x-spindle deploy <spec> --environment <file> --placement <file>` runs component
`spindle-control`, which already exists in spindle's own specification and owns
`spindle.deployment` and `spindle.placement`. So the control process is itself a spindle
instance: it runs spindle's own specification on `spindle-kernel` (declare and retire targets,
plan, place, launch, report exit), plus three runtime parts:

1. **Launch** through the `Launcher` of each target.
2. **Collect**: a telemetry listener per transport; keeps the last 15 minutes of samples per
   instance in memory (ring buffer); optional write to a file for later replay.
3. **Serve** on `127.0.0.1` only:

   | path | answer |
   |---|---|
   | `GET /api/deployment` | components, bindings (from the IR), instances, targets, requests, states (targets and requests from the views `TargetState` and `InstanceState`, § 5a) |
   | `GET /api/catalogue` | the derived counter catalogue |
   | `GET /api/stream` | Server-Sent Events: one message per sample per instance, plus state changes |
   | `GET /api/views/<component>/<view>` | a view answer, queried through the instance's own ingress, read only |
   | `GET /` | the UI |

   The API is read only in this design: the UI starts and stops nothing. A random token is printed
   with the URL (`http://127.0.0.1:7341/?t=…`); every request without it, or with a `Host` header
   other than `127.0.0.1:<port>` or `localhost:<port>`, is refused, which stops other local users
   and DNS rebinding from another site.

Spindle's own `ess/` gets a domain `spindle.observe` for the nouns the API returns (Sample,
Counter, Catalogue), so the API types are specified, and `ess` projects their JSON Schema.

## 5a. What `spindle.placement` declares

`ess/domains/placement.yaml` is the model the control process runs. What it declares, and what
stays a runtime rule outside it (each item names the case in
`crates/spindle-kernel/tests/spindle-kernel/placement.rs` that checks it):

- **Admission gates placement.** Nothing of a deployment that is not admitted is planned, placed
  or launched; a running deployment counts as admitted. `PlanInstance` answers
  `unknown-deployment` for a deployment no one offered and `not-admitted` for one that is not
  admitted, both with `DeploymentNotAdmitted`, and creates no instance; `PlaceInstance` answers
  `not-admitted` and refuses the instance; `LaunchInstance` answers `not-admitted` with
  `DeploymentNotAdmitted` and the instance stays `Placed`, which covers a deployment stopped after
  its instance was placed. Both errors name the deployment. `LaunchInstance` reads the deployment
  only for a `Placed` instance, so a planned, refused, running or exited one answers `wrong-state`
  first, as `PlaceInstance` answers a decided one. `LaunchInstance` decides it with a guard over
  the deployment its instance names, true unless it is `Admitted` or `Running`. `PlanInstance` and
  `PlaceInstance` keep it an `external:` outcome, which the control process answers from the
  stored `spindle.deployment.Deployment`: as a guard, `PlanInstance`'s leaves ESS no way to
  arrange a placed instance of a stopped deployment, and `PlaceInstance`'s no way to force its
  other refusals (`an_instance_of_a_refused_deployment_cannot_be_placed`).

- **A placement refusal names its cause.** `PlaceInstance` has one refusal per cause, asked in the
  order `spindle_target::place` lists its reasons: `target-retired`, `environment-mismatch`,
  `not-admitted`, `above-ceiling`. The first that holds is taken; `InstanceRefused.cause` and the
  instance's `refusal` record it as `TargetRetired`, `EnvironmentMismatch`, `NotAdmitted` or
  `AboveCeiling`, the order `RefusalCause` declares, and `spindle_target::Refusal::cause` names
  each reason's variant. The model records one cause. `spindle_target::place` lists more: a
  retired target, then an environment mismatch or, when the environments match, an admission
  that refused with every capability it lacks, then each resource over the ceiling, and
  `spindle_target::start` refuses with that list (`StartError::Refused`); the model records its
  first. `place` does not read the deployment's state, so it gives no reason for an offered or
  stopped deployment; that reaches the model only through the `not-admitted` answer. The four
  stay `external:`: ESS reads one related row per command and compares none of its fields with
  the instance's or another row's, and a guard on the target's state leaves ESS no way to force
  the other three (`a_placement_refusal_names_its_cause`).

- **Targets and requests are published by views.** `InstanceState` publishes each instance's
  state, deployment, component, settings, target, request and refusal; `TargetState` publishes
  each target's state, kind, environment and ceiling. `GET /api/deployment` answers its targets
  and requests from these two views (`targets_and_requests_are_published_by_a_view`), and with
  `TargetState` ESS synthesises the refusal of `RetireTarget` on a retired target
  (`retire_target_is_synthesised`).

- **A retired target takes no further instance.** `RetireTarget` moves a target from `Available`
  to `Retired`, which is terminal; retiring it again answers `TargetAlreadyRetired` and changes
  nothing. An instance planned onto a retired target is refused `target-retired` when it is
  placed. Instances already placed or running there are not moved; the operator retires a
  target to stop placing on it, not to stop what runs (`retire_target_is_stated`).

- **The ceiling bounds one instance.** `Target.ceiling` is the most one instance may take on the
  target, in vCPUs, memory MiB and disk MiB, declared with the target. An instance whose request
  exceeds the ceiling in any resource is refused `above-ceiling` with cause `AboveCeiling`. The
  model records the request as the instance asked for it, a zero left as zero, and
  `InstanceState.request` publishes it as requested; `spindle_target::place` raises each zero to
  the ceiling and the launcher applies those limits, so a placed instance never runs unbounded
  on a target that bounds it (`target_ceiling_is_stated`).

- **`Browser` is a target kind without a launcher.** Beside the kinds in § 3's transport table,
  `TargetKind` declares `Browser`, a browser tab, as `spindle_target::TargetKind` does. A
  target of that kind can be declared and planned onto; no launcher starts one yet, and § 3 gives
  it no telemetry endpoint (`browser_target_kind_is_stated`).

- **An exit reported for a planned instance changes nothing.** `ReportExit` moves only a `Placed`
  or `Running` instance to `Exited`. For a `Planned` instance, as for a `Refused` or `Exited` one,
  it is accepted as `already-ended` and changes nothing: no launcher ran it, so the report carries
  nothing to record (`report_exit_of_a_planned_instance_is_stated`).

## 6. The UI

- Vue 3, TypeScript, Vite, pnpm, in `ui/` (the browser rule in the workspace `CLAUDE.md`). The
  built bundle is embedded in `b10x-spindle` at compile time, so `deploy` needs nothing installed.
- TypeScript types for the API are generated from the Rust types and drift-checked by
  `task check`.
- Three screens:
  1. **Topology**: one card per component, edges for each binding with live rate and redelivery
     count, state and target per instance. A sparkline for CPU and memory of quota.
  2. **Instance**: per command and outcome, rate and count; latency histogram; events appended;
     store bytes; channel per peer; timer on-time / late / dropped; the recent answers; the console
     tail from the launcher.
  3. **View**: any view the component declares, rendered as a table; for rally, `MatchState` is
     also drawn as the board.
- No chart library at first: SVG sparklines and bars.

The observability console's sources and pages are declared before it is built, in
`spindle.observe.ConsolePages` (`story:console-pages-specified`): its sources, one Prometheus URL
and one or more model URLs, and for each model one page per domain, command, view, event and
external node of its topology, one per component and one per component's store, one system page
and one request page. A page shows what two rules pick from `spindle.observe.MetricFamilies`,
never a family named in the console. `ConsoleLatencyRule` (`level`, `unit` `seconds`, `labels`)
picks every `histogram` family at the level that carries the labels, one panel each with the rate
and the p50, p95 and p99. `ConsoleErrorRule` (`level`, `labels`, `label`, and `status_classes` or
`results`) picks the one `counter` family at the level that carries them, counted where `label`
takes one of the values of its one list, a label whose values `spindle.observe` enumerates and the
list typed by that enum: `status_class` with `status_classes` (`4xx`, `5xx`,
`spindle.observe.StatusClass`) on the request page, `result` with `results` (`refused`,
`spindle.observe.ViewReadResult`) on a view page; the other list is absent. A node page reads one
level and selects its node's series by `domain`, `kind` and `name`; a system, domain or component
page holds one section per level. `ess/fixtures/observe/console/` holds the pages of the rally
example and of a fixture that asks external causes, derived from the IR and the families by
`crates/spindle-cli/tests/spindle-cli/console_pages.rs`, which fails on a stale fixture.

## 7. Export

`/metrics` in Prometheus text and an OTLP exporter, both fed from the same samples. The metrics
are not exported over OTLP yet. The traces are: a served `run --observe --observe-traces` sends
each trace it records over OTLP/HTTP with JSON encoding to the `[http.<name>]` call the
environment's `[observe] otlp_traces` names (`story:otlp-trace-export`, § 10).

A served run (`b10x-spindle run` over `http-loopback`, not `deploy`) gets its own Prometheus text,
request log and topology under the reserved prefix `/__spindle/`; § 10 specifies their answers.
The control process of `deploy` serves the deployment's samples as Prometheus text at
`GET /__spindle/metrics`, behind its token and `Host` check (`story:control-process-metrics`):
the families the instances' frames feed, the commands, failures, command and decision durations,
events, bindings, retries, timer ticks, store rows, bytes, reads and appends, and the view reads,
durations and rows returned, each series written per command with the placement's instance id as
its last label, `placement` (Prometheus sets `instance` itself), and each instance at the counts
of its frame of the highest sequence, kept past the 15-minute window. It also writes the four
queue gauges of each running instance from that frame's `queues` (`story:deployed-queue-gauges`),
labelled as a served run labels them: a binding only where the instance's component may report
it (an `at_least_once` binding whose event it publishes, a periodic binding whose command it
accepts, `spindle_ingress::reportable_queues`), its domain taken from the control process's own
model; an instance that no longer runs writes none. `GET /api/stream` leaves `queues` out.
`GET /__spindle/metrics/families` describes those families as a
`spindle.observe.MetricFamilies`. The families a frame does not carry (admission, external
causes, entity rows, resets, bound refusals, seed commands, the scrape and the series mode, and
the `spindle_http_*` families) stay with the served run.

## 8. Order

| # | story | needs |
|---|---|---|
| 1 | `telemetry-counters`: the `Telemetry` port, counters in kernel, store, channel and timer, the derived catalogue, `b10x-spindle metrics` | wave 1 |
| 2 | `telemetry-transport`: `spindle-telemetry/1` frames over a Unix socket and vsock; guest resource readings | 1 |
| 3 | `launcher-resource-sampling`: host-side CPU and memory per instance for process, QEMU, Firecracker | the target contract |
| 4 | `control-process-serves-the-api`: `b10x-spindle deploy`, collection, the read-only API with token and Host check | 2, 3 |
| 5 | `observe-ui`: Vue topology, instance and view screens, embedded | 4 |

The first visible result is story 1 plus the terminal view: `b10x-spindle play` can print the
counters under the board before any of the transport exists.

## 9. Open

- Sample period: 1 s fits rally (one tick per second). A busy service may want 250 ms. Traces
  per request are in scope and opt-in, in this order: the nouns (`story:trace-nouns-specified`,
  § 10), one span tree per request with its trace id in the request log
  (`story:request-span-tree`, done: `run --observe --observe-traces`, § 10), export over OTLP
  (`story:otlp-trace-export`, done: `[observe] otlp_traces`, § 10), and a trace that
  follows an event from one component process to another (`story:trace-crosses-processes`).
- Whether `spindle.observe` is the right home for the API nouns or whether they belong in
  `spindle.placement` as views. Answered for the nouns of § 10: they live in `spindle.observe`.
  A request record, a metric family and a topology edge are what a served run answered or
  exposes, not state any command of `spindle.placement` decides, so there is no entity whose view
  they could be. Still open for the deploy API's nouns.

## 10. The reserved routes of a served run

`epic:runtime-observability`. `b10x-spindle run`, serving a specification over `http-loopback`,
reserves the prefix `/__spindle/` on its own listener. With `--observe` it answers the routes
below; without it every path under the prefix answers `404`. A specification route under the
prefix is refused at start, flag or not. Each route answers `GET` only, any other method `405`.

Every process of a split run answers `requests`, `metrics`, `metrics/families` and `topology` too,
for the component it runs (`story:component-process-observe`): `run --component <name>
--observe`. A component reached over the network answers them on its ingress, behind the ingress's
token, `Host` check and, where it trusts a front, the proxy's secret; one reached in process only
on `--observe-listen <ADDR>`, a loopback listener guarded by the same setting `ingress_token` that
routes no operation. One surface and one recorder per process: the decider notes each external
answer on the recorder of the surface it observes on. The counts are the process's own, and its
host times its own admission. The front's reserved routes stay out.

| route | answer | format | noun in `spindle.observe` |
|---|---|---|---|
| `GET /__spindle/requests` | the totals per class since start and the last N requests, newest first; `?class=` keeps only the classes it names | `spindle-requests/1` | `RequestLog` (`RequestTotals`, `RequestRecord`, `RequestClass`, `OperationKind`, `ExternalAnswer`, `AnswerSource`, `UnmetInput`) |
| `GET /__spindle/metrics` | Prometheus text, `text/plain; version=0.0.4` | the exposition format | `MetricFamilies` (`MetricFamily`, `MetricKind`, `MetricLevel`, `MetricUnit`; the label vocabulary `MetricLabel`, `MetricLabelKind`): the families exposed, by name, type, labels, level and unit |
| `GET /__spindle/metrics/families` | every family `GET /__spindle/metrics` exposes, in its order, the same in both series modes; the query is ignored | JSON | `MetricFamilies` |
| `GET /__spindle/ui` | the observe panel: one HTML page, script and style inline, framable by any page; its `Content-Security-Policy` allows inline script and style and `connect-src 'self'` only; it reads `./requests` beside itself; `503` from a binary built without `ui/dist-panel/panel.html` | `text/html` | none: it renders `RequestLog` |
| `GET /__spindle/topology` | the graph of the served specifications, with live numbers per edge | `spindle-topology/1` | `Topology` (`TopologyNode`, `NodeKind`, `TopologyEdge`, `EdgeKind`, `EdgeTraffic`, `StatusCount`, `SourceCount`) |
| `GET /__spindle/traces/{trace_id}` | with `--observe-traces`, the span tree of the request whose record names `trace_id`, while the record is in the ring; `404` for any other id, and for every id and method without the flag | `spindle-trace/1` | `Trace` (`Span`, `SpanLevel`, `SpanResult`, `StoreAccess`, `TraceId`, `SpanId`) |

- **The class follows who answered, not the status.** A declared outcome of a command, or a
  view's rows, is `served`, whatever status the binding gives it: `410 already-done`, and also a
  declared outcome bound to `501` or `503`. `not-served` is only spindle's own `501`, for an
  operation the ingress cannot route, the kernel does not run or the host does not read, or for an
  external cause nothing answered. `failed` is only a `5xx` spindle itself answered other than
  that `501`. `403` "not granted" is `not-granted`; any other `4xx` the ingress or ESS's standard
  refusal answered before the model is `refused`; no route or wrong method is `unrouted`. A
  record's `reason` is the answer's `refused` text, absent for `served`.
- **Requests under `/__spindle/` are neither recorded nor counted**, so polling does not move a
  number. A reset clears no record and no counter.
- **The metric families are a contract.** The exposition's `# TYPE` lines equal
  `ess/fixtures/observe/metrics/families.json` in name, kind and order. The counters of
  `spindle-telemetry`'s catalogue (§ 2) are exposed under these families, with their dotted names
  split into labels. Each family in the fixture also names its `level`, where in the run it
  measures, and its `unit`, `none` for a family that counts things the other units do not name.
- **The label vocabulary is `MetricLabel`**: `domain`, `component`, `kind` (`MetricLabelKind`:
  `entity`, `command`, `view`, `event`, `external`, `binding`, and `console` for a request to the
  console) and `name` (the qualified name of what `kind` names; a series whose `kind` is
  `console` carries no `name`). No label value is an entity identity, an actor, a path value or
  anything else the model does not declare, so a family whose labels all come from this
  vocabulary has its cardinality bounded by the model. The series of a request to the console
  (their `kind` is `console` where the family has that label) hold values Spindle defines in two
  labels whose values otherwise come from the specification: `route` holds the console's own path
  and `operation` holds `<METHOD> <path>`. The 33 families specified with the vocabulary
  (`story:observe-label-vocabulary`), `spindle_trace_exports_total`
  (`story:otlp-trace-export`) among them, keep their own labels, and
  `spindle_http_request_duration_seconds` carries `domain`, `kind` and `name` beside its own
  `method` and `route` (`story:request-histogram-operation-labels`). Some of their labels hold
  values Spindle defines, not the model: `carried`, `class`, `counted`, `exported`, `failure`,
  `method`, `mode`, `refusal`, `result`, `retried`, `source`, `status_class` and `timed`.
- **The decision and the store are timed apart from the command**
  (`story:store-and-kernel-durations`). `spindle_command_decision_duration_seconds` exposes the
  catalogue's `command.<CommandName>.decision.duration_us`; `spindle_store_read_duration_seconds`
  its `store.<EntityName>.read.duration_us`; `spindle_store_append_duration_seconds` its
  `store.<EntityName>.append.duration_us` and `event.<EventName>.append.duration_us`. All three
  are labelled from the vocabulary alone, `component`, `domain`, `kind` and `name`, so an
  aggregated scrape writes `domain` and `name` empty. `CountingStore` times each load, scan and
  landed write (a group's time shared between its writes) and adds it to its component's store
  time (`Counters::stored`); `Host::execute` records the decision as its time around the kernel
  less the store time every component's counters gained during the call. A count, a refused write,
  a write of nothing and a call about an entity the component does not own (a reset scans every
  entity) add store time without a sample (`Record::StoreTime`, or a `Record::Stored` the catalogue
  has no entry for), so the decision leaves them out too. The event and dead-letter reads are not
  timed. `spindle_command_duration_seconds` keeps timing the
  whole call.
- **Admission is timed once per component, at start** (`story:admission-durations`).
  `spindle_admission_duration_seconds` is a gauge at level `admission`, labelled `component`, one
  sample per component admitted: how long deriving its requirements and matching them against the
  environment took when the run started, in whole microseconds rounded up, so it is never 0. It
  does not move after the start. Only `Host::with_stores`, the path of `run`, times admission
  (`admit_timed`, kept by `Reader::admission_durations`); a host opened through `Host::new`,
  `Host::supplied` or `Host::admitted` keeps no duration and writes no sample. A gauge rather than
  a histogram: each series would hold one observation and never move.
- **Each view read is counted and timed, with the rows it returned** (`story:view-read-families`).
  Three families at level `view`, labelled `component`, `domain`, `kind` (`view`) and `name`:
  `spindle_view_reads_total` (and `result`, `answered` or `refused`) exposes the catalogue's
  `view.<ViewName>.answered` and `view.<ViewName>.refused`; `spindle_view_read_duration_seconds`
  its `view.<ViewName>.duration_us`, every read answered or refused; and
  `spindle_view_rows_returned_total`, unit `rows`, its `view.<ViewName>.rows_returned`: the rows
  of each answered page, not its total, a one-row read 1 when found and 0 when absent. A read
  counts on the component that owns the view's source, where `Host::view`, `Host::listed_with` or
  `Reader::listed_with` records it once per call (`Record::Viewed`, `Sink::viewed`); `list` and
  `list_with` read through `listed_with`, and the reader's position retries stay one read. A read
  is refused when the view is found and the read then fails; a read of a view the run does not
  have (`NoView`) is not counted, nor a request whose query value does not parse, which the
  ingress refuses 400 before the host reads. `rows_returned` counts the rows the host's read
  returned, which a `single`-form route then answers as one. The runtime's own reads are not
  client reads: `play`, whole or `--component`, reads `MatchState` on each tick through
  `Host::view_uncounted`, which counts nothing; an instance `deploy` launches runs as `run
  --component` and reads no `MatchState` of its own. The rows are a counter, not a histogram: every histogram holds
  microseconds, and a rows histogram would change what `HistogramValue.sum_us` means on the wire.
  Each view adds one histogram and three counters to a frame, within `FRAME_LIMIT`'s derivation.
- **A delivery, a tick and an external answer are timed** (`story:binding-external-timer-durations`).
  `spindle_binding_delivery_duration_seconds` (level `binding`) exposes the catalogue's
  `binding.<binding>.delivery.duration_us`, and `spindle_timer_tick_lag_seconds` (level `timer`)
  its `binding.<binding>.tick_lag_us`, both labelled `component`, `domain`, `kind` (`binding`)
  and `name`, the binding id. ESS declares bindings above the domains, so `domain` is the domain
  of the command the binding invokes. A delivery runs from the envelope leaving the sender's
  outbox to its command having run at the receiving component: `Sender::flush` takes the sending
  host's civil time and puts it in each envelope as `sent_at_us` (microseconds since the Unix
  epoch, optional on the wire, kept by a redelivery), and the receiving host records its own
  civil time less that, after the command and its retries ran. An envelope without the field, or
  with an instant before the receiving host's start (its clock's civil time when it was built),
  is delivered and counted but not timed; one after the receiver's clock records 0, so a skewed
  or forged instant never records more than the receiver's uptime. A tick's lag runs from its
  deadline to the instant on the host's clock its command starts. Both are catalogue
  histograms, fed only by their records, so the control process of `deploy` writes them too.
  `spindle_external_answer_duration_seconds` (level `external`) is labelled `component` and
  `domain` of the command, `kind` (`external`), `name` of the cause as the topology names it,
  `<command>/<outcome>`, and `source`, so two causes of one command answered by one source are
  two series: the served run's observed decider times its whole answer, an HTTP call included,
  and notes it on the recorder beside `spindle_external_causes_total`. It is no catalogue entry
  and no record, so a frame does not carry it and the control process does not write it. Each
  binding and timer adds one histogram to a frame: `FRAME_LIMIT`'s derivation counts 720 histograms and 3,500 counters.
- **What waits is a snapshot the host publishes** (`story:queue-families`). Four gauges at level
  `queue`: `spindle_outbox_envelopes` (unit `envelopes`) and `spindle_outbox_oldest_age_seconds`
  (unit `seconds`), labelled `component`, are the envelopes a component staged and has not sent,
  in its outbox or waiting for another attempt, and how long the oldest of them has waited;
  `spindle_binding_unacknowledged_envelopes` (unit `envelopes`) the envelopes of an
  `at_least_once` binding sent and not acknowledged, labelled `component` (the sender), `domain`
  (of the invoked command), `kind` (`binding`) and `name`; `spindle_timer_pending_ticks` (unit
  `ticks`) 1 while a periodic binding has a tick pending, else 0, labelled the same with
  `component` the accepting one. The scrape reads them beside the host's thread, which holds the
  senders and the timer: the host builds an immutable snapshot (`spindle_host::queues`, from each
  component's `Sender` and the `Timer`) after each publish and flush, each settle (in one process,
  and at the end of `settle_remote`, which `Host::deliver` runs), and after `advance`, `start` and
  `stop`, and, while a call of a component run on its own waits on its peers, each time it reads its
  links again; it replaces one `Arc` behind a `Mutex` with it; `Reader::queues` clones that `Arc`,
  so either side holds the lock only to clone or replace it. The host builds one only while a
  reader holds that `Arc`, and once more as `Host::reader` hands one out, and each only where what
  waits differs from the last one published (`queues::unchanged` compares without building): a
  run without `--observe`, whose listener's reader is made `Reader::without_queues`, builds none,
  and a component process, whose telemetry sender holds a reader for life where its launcher asks
  for `queues` and which calls `Host::deliver` every millisecond, builds none while idle
  (`Host::queue_snapshots` counts them). A snapshot counts each binding's unacknowledged envelopes
  in one pass over the envelopes in flight. `Sender::publish` takes the staging instant, the host's
  `clock.wall()`, which the outbox and the retry queue keep (`Sender::oldest_staged`); the scrape
  writes the reader's civil time less the oldest, 0 when none waits. The snapshot holds each
  periodic binding's `Timer::pending_from` (its pending tick's
  deadline, else its next grid deadline; none while its tick is open or it is stopping), and the
  scrape writes 1 where that instant is at or before the reader's clock: a deadline that passed
  since the last `advance` shows without the host's thread. A series is written from the first
  scrape that finds it non-zero, then on every scrape, at 0 too, remembered by the recorder as an
  entity's rows are. In one process the host stages, flushes and acknowledges within one call, so
  between calls these gauges are mostly 0; what waits builds up across processes. A deployed run
  writes them on its control process from each running instance's last frame, which carries the
  instance's own reading where its launcher asks for it (`story:deployed-queue-gauges`). A served
  run on the system clock starts
  its periodic bindings (`story:periodic-bindings-in-run`), so `spindle_timer_pending_ticks` reads
  1 between a deadline and the turn that runs its tick.
- **The topology is derived, never authored**: from the loaded specifications and the routes the
  ingress serves. A `contains` edge carries no traffic. Node ids are unique within one
  specification's topology: `ingress`; the specification by its system identifier prefixed by
  its kind (`specification:tasks`), so a system called `ingress` is not the ingress; a domain,
  command, view or event by its qualified name prefixed by its kind
  (`command:tasks.board.OpenTask`); an external cause by its command and outcome
  (`external:tasks.ledger.Settle/settled`); a binding by its binding id,
  which is not a qualified name (`binding:record-closure`). A binding id is unique only within its
  specification, so ids across several specifications behind one ingress are
  `story:one-ingress-several-specifications`'s to settle. A host that runs part of a
  specification, a component process of a split run, leaves out what another process runs
  (`story:component-process-observe`, D4): each domain owned by a component it does not place,
  with its commands, views, events and external causes; a binding is kept where the event it
  carries or the command it invokes is kept, and an edge with either end left out is left out.
  With every component placed, or none declared, nothing is left out, so one process answers as
  before; the format does not change.
- **Formats are enforced.** `format` is a one-value enum in each answer (`spindle-requests/1`,
  `spindle-topology/1`), so the schema refuses any other; a status class is one of `2xx`, `3xx`,
  `4xx`, `5xx`; a request log's `capacity` is 1 to 10 000.
- **A trace is kept per request, on request** (`story:trace-nouns-specified`,
  `story:request-span-tree`). `spindle.observe.Trace`, format `spindle-trace/1`, is the answer of
  `GET /__spindle/traces/{trace_id}` on a run given `--observe --observe-traces`: a `trace_id` and
  the spans as a flat list, each naming its parent by
  id, ordered by `start_us`, parent before child where two start together; a process that holds
  part of a trace answers that part with no change of type. Ids are W3C Trace Context's,
  `TraceId` 32 and `SpanId` 16 lowercase hexadecimal digits, not all 0, so an OTLP exporter and a
  `traceparent` header pass them on unchanged. A `Span` names the level it times (`SpanLevel`,
  each word a `MetricLevel` with a duration family), the label values of the vocabulary
  (`component`, `domain`, `kind`, `name`), `access` (`StoreAccess`) exactly at `store` and
  `source` (`AnswerSource`) exactly at `external`, its `start_us` (microseconds since the Unix
  epoch, as `sent_at_us`) and `duration_us`, and its result (`SpanResult`: `ok`, `refused` by the
  model, `failed` in the runtime). Its parent is the span that caused it, and every span lies
  within its parent but a `binding` span, which starts no earlier and may end after it, as an
  event is delivered after the command that published it committed. `RequestRecord.trace_id` is
  optional and the request log stays `spindle-requests/1`: a run that does not trace writes the
  same records as before.

  How a served run builds one (`story:request-span-tree`, D1 to D8):

  - Every request the ring records has a trace, kept as long as its record: `--observe-requests`
    bounds the traces too. A console request and an unrouted one are their ingress span alone:
    the collector is armed for a command or view route only, so a dead letter replayed from the
    console opens no span either. A trace keeps its first 256 spans, the ingress span among them; a parent opens before its
    children, so the spans kept form one tree, and `dropped_spans` counts the rest.
  - The ingress span is the record's own measurement: `start_us` is its `at` in whole
    microseconds, `duration_us` its `duration_us`. Every other span is timed on the monotonic
    clock from the instant the listener read the head, `start_us = at_us + floor(start - head)`,
    and nests as its instants do.
  - The thread that answers the request collects its spans (`spindle_telemetry::spans`): the
    host's thread for a command, a reset or a host-side read, the read thread for a view read
    beside it. A thread no request armed pays one thread-local read per sample and allocates
    nothing; whether the run traces is a flag on the recorder's handle, read without the ring's
    lock, and a trace is written before the lock is taken, then inserted under it.
  - The host opens the `command` span around its whole call of the kernel, the interval of the
    `spindle_command_duration_seconds` sample, store time included, and the `binding` span of
    each envelope it delivers in the process, from the flush that sent it to its command having
    run, under the command span that staged it, holding one command span per attempt. The
    counters hand over each store and view sample that landed a histogram sample, the run's
    decider each external answer, each under the innermost span open; a store call with no
    command open, as a reset's scans, makes none. A store span names the component whose store
    the sample landed on; for an event's append that is the component whose command emitted it,
    which need not own the event's domain; the label rule (`problems`' R21) accepts that component beside
    the owner.
  - Each arming of a thread takes the next value of one process-wide counter. An envelope a
    request left in flight (the host stops settling at the first delivery that fails in it) and
    a later request delivers opens no span there, nor does anything it runs: its parent belongs
    to another arming.
  - The trace id is the 32 hexadecimal digits of a version 4 UUID; span ids are a random base
    per trace plus each span's index. Tracing is refused with `--component` until an envelope
    carries trace context (`story:trace-crosses-processes`).

  How a served run exports one over OTLP (`story:otlp-trace-export`, D1 to D8):

  - Where the environment's `[observe]` table names an `[http.<name>]` call as `otlp_traces`
    (method `POST`, refused otherwise when the document is read), a run given `--observe-traces`
    sends every trace the ring records to it as OTLP/HTTP with JSON encoding, written by hand
    with `serde_json` and posted by the call every `[http.<name>]` table makes: `https://`
    verified, `http://` to loopback only, the secret as a bearer token, bounded by `timeout_ms`.
    No crate is added. Without the flag the run prints one line and exports nothing.
  - One `ExportTraceServiceRequest` per post, keys sorted: one resource per component
    (`service.name` the component, the system's name for a span with none, `service.namespace`
    the system's, `telemetry.sdk.name` `b10x-spindle`), one scope `b10x-spindle` at the workspace
    version. A span keeps its ids, its times as Unix nanoseconds (`start_us * 1000`,
    `(start_us + duration_us) * 1000`), is named by its level, the access at `store` and its
    `name`, is kind 2 at `ingress`, 5 at `binding`, 3 at an `external` a call answered and 1
    otherwise, has status 2 for `failed` and 0 for `ok` and `refused`, and carries its label
    fields as `spindle.*` string attributes. `dropped_spans` is `spindle.dropped_spans` on the
    trace's first span, the one whose parent is not in the list.
  - The listener thread hands each trace, the value the ring shares, to a queue as long as the
    ring with `try_send` once the ring's lock is released, and drops it where the queue is full.
    One thread, `spindle-otlp`, waits for a trace, takes each other one queued up to 64, and
    posts them. A post that fails drops its batch; the next one waits a pause that doubles from
    100 ms up to the call's `backoff_cap_ms`, reset by a success. The run's end halts the thread
    at step 2 of its order, after the post under way; queued traces are not sent.
  - `spindle_trace_exports_total{exported}` counts each trace `sent`, `failed` or `dropped`, each
    series from its first count; one stderr line says when the export starts failing, naming the
    call and never its URL, and one when it succeeds again.

The nouns are projected and checked as the deploy API's are (§ 5): `OBSERVE_ROOTS` in
`Taskfile.yml` names `RequestLog`, `MetricFamilies` and `Topology`, `task generate:observe`
writes their JSON Schema, Rust (`spindle-observe-api`) and TypeScript (`ui/src/api/generated`),
and `task check` fails on drift. The fixtures are `ess/fixtures/observe/requests/scripted.json`
(the epic's scripted sequence on the `ingress` test specification), `requests/declared-5xx.json`
(declared outcomes bound to `501` and `503`, each `served`), `metrics/families.json` and
`topology/tasks.json` (the same specification after that sequence); each validates against its
schema, and `ui/src/api/types.test.ts` reads each through its generated type. `Trace` is a root
too: its fixture `traces/rally-open-match.json` (one rally `OpenMatch` trace, written by hand, no
run writes one yet) and `requests/traced.json` (the record that names it) validate the same way,
and `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs` holds the rules a JSON Schema cannot:
the id form, one root, parents, nesting and labels the model declares.
