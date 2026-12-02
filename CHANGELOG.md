# Changelog

This file follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and Spindle
follows [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html). Bare tags such as `0.1.0`
are Spindle's releases.

## [Unreleased]

## [0.55.0] - 2026-12-02

### Added

- An environment's `[observe]` table names, as `otlp_traces`, an `[http.<name>]` call (method
  `POST`); a served `run --observe --observe-traces` exports every trace it records there as
  OTLP/HTTP with JSON encoding (`ExportTraceServiceRequest`), from a thread of its own, at most 64
  traces per post: the trace's W3C ids unchanged, its times as Unix nanoseconds, one resource per
  component, the label fields as `spindle.*` attributes, `failed` as an error status and
  `dropped_spans` on the first span. A request never waits: a trace that finds the queue (as long
  as `--observe-requests`) full is dropped, a post that fails drops its traces, and
  `spindle_trace_exports_total{exported}` counts each trace `sent`, `failed` or `dropped`, the
  33rd family; one stderr line says when the export starts failing, naming the call and never its
  URL, and one when it succeeds again. Without `--observe-traces` the run says the table is not
  exported. No crate is added (story:otlp-trace-export).

### Fixed

- An `[http.<name>]` call sends its method in uppercase. The document accepts `method = "post"`
  in any case for an `[egress]` call and for `[observe] otlp_traces`, and a server reads the
  method case-sensitively; before, an `[egress]` call whose method was written `post` reached
  its webhook as the unknown method `post` (story:otlp-trace-export).

## [0.54.0] - 2026-12-02

### Added

- `b10x-spindle run --observe --observe-traces` keeps a trace per request: each request the
  ingress answers gets a `trace_id` in the request log and its trace at
  `GET /__spindle/traces/<trace_id>` (`spindle-trace/1`), a flat list of spans under the request's
  root: each command the host runs, each binding it delivers in that request, each store load,
  scan and write and each view read the counters time, and each external answer under the
  command that asked. A trace keeps at most 256 spans, its root included, and counts the rest in
  `Trace.dropped_spans`; it goes with its request's record. An envelope staged in one request opens
  no span in a later one. A console request, a dead-letter replay among them, is its ingress span
  alone. An event's append names the component whose command emitted it, which need not own the
  event's domain; the trace rule R21 accepts that component beside the owner. Without the flag
  the route answers 404, no request takes the request ring's lock to learn whether it is traced,
  and a thread no request armed collects nothing: one thread-local flag per sample, no lock and
  no allocation; with it, a trace is written outside that lock (story:request-span-tree).
- `spindle-kpi check --not-held <id>`: a figure not measured on purpose is neither missing nor
  compared, and the check names it in a note; an id no lane enum holds is refused.

### Fixed

- A Rust cache miss no longer fails the Gate on `build.gate.test_build_ms`: on CI the figure is
  held only when the Gate's rust-cache step restored the cache by its exact key, the rule of the
  wall-time figures; on a miss the Gate prints `not held: cache miss`, records nothing and passes
  (`scripts/kpi-cache-hit.sh`). Off CI it is recorded as before.
- The rust-cache key no longer moves with a runner image's own stable toolchain: every job that
  restores the Rust cache first uninstalls each toolchain but the one `rust-toolchain.toml` pins
  (`scripts/only-the-pinned-toolchain.sh`). The key still changes with the pin, `Cargo.lock` and
  the manifests.

## [0.53.0] - 2026-12-01

### Added

- `spindle.observe.Trace` (format `spindle-trace/1`) and `spindle.observe.Span` specify the trace
  of one request before any run writes one: a trace id and its spans as a flat list, each with its
  parent's id, the level it times (`SpanLevel`, each a `MetricLevel` with a duration family), the
  label values of the metric vocabulary, `access` at `store` and `source` at `external`, its start
  and duration in microseconds and its result (`SpanResult`). Ids take the W3C Trace Context form
  (`TraceId`, `SpanId`). `RequestRecord` gains an optional `trace_id`, which no run writes yet; the
  request log stays `spindle-requests/1`. The schema, the Rust types of `spindle-observe-api` and
  the UI's TypeScript types are regenerated; a rally `OpenMatch` trace fixture and the record
  naming it validate against them, and the rules a schema cannot hold (id form, one root, parents,
  nesting, labels the model declares) are checked by a test module. Nothing a run answers changes
  (`story:trace-nouns-specified`).

### Fixed

- The PostgreSQL small-view cases of the concurrent-reads tests write their loans in one group
  before the host opens and run every block of commands, 40 each way, under their deadline, so a
  runner's load no longer decides how many commands they count; the loaded case measures at the
  floor and at twice it. No product crate changes (`story:loaded-runner-writer-verdict-flake`).

## [0.52.0] - 2026-12-01

### Added

- The control process of `deploy` writes the four queue gauges at `GET /__spindle/metrics` for
  each running instance (`spindle_outbox_envelopes`, `spindle_outbox_oldest_age_seconds`,
  `spindle_binding_unacknowledged_envelopes`, `spindle_timer_pending_ticks`), labelled as a served
  run labels them with `placement` last, and lists them at `/__spindle/metrics/families`. A
  telemetry frame gains the optional field `queues`, what waits in the instance on its own clock,
  sent only where the launcher's new variable `SPINDLE_TELEMETRY_READS` names it, which the process
  launcher and the QEMU guest's init set to `queues`: a control process of an older release is
  never sent it, a newer one reads an older instance's frames without it, and the reading ignores a
  key it does not know. Each series is written from the first frame that finds it above 0, the
  outbox's age on its own, as a served run writes it. A binding is written only where the
  instance's component may report it (`spindle_ingress::reportable_queues`), an instance that no
  longer runs writes none, and `GET /api/stream` leaves the field out. A host builds a queue
  snapshot only where what waits changed since the last one, so an idle component process builds
  none, and a call waiting on its peers publishes what it waits for (`story:deployed-queue-gauges`).

## [0.51.0] - 2026-12-01

### Added

- `run --component <name> --observe` answers `GET /__spindle/metrics`,
  `/__spindle/metrics/families`, `/__spindle/requests` and `/__spindle/topology` for the component
  it runs, where `--observe` beside `--component` exited 2 before; `--observe-requests` and
  `--observe-series` are taken with it. A component reached over the network answers them on its
  ingress, behind its token, `Host` check and, where it trusts a front, the proxy's secret; one
  reached in process only on `--observe-listen <ADDR>`, a loopback listener guarded by the same
  token that routes no operation, whose bound address the listening line names as `"observing"`.
  `--observe` without `--observe-listen` on a component with no ingress, `--observe-listen` on a
  component reached over the network or given the setting `ingress`, off loopback or without
  `SPINDLE_SETTING_INGRESS_TOKEN` each exit 1 before anything listens. Each family counts what the
  process ran, its external answers included, and it writes one
  `spindle_admission_duration_seconds` sample, its component's: `Host::component` now times its
  admission. The topology of a host that runs part of a specification leaves out the domains of
  the components it does not run, with their nodes and every edge to them; one process answers as
  before (`story:component-process-observe`).

### Fixed

- Every `curl` download of CI, the release workflow and `scripts/firecracker-fetch.sh` retries on
  any error, a non-standard HTTP answer such as 618 included, with `--retry 5 --retry-all-errors
  --retry-max-time 120` in place of `--retry 3`, which retried only a timeout and HTTP 408, 429,
  500, 502, 503 and 504. `task check:every_download_retries_every_error`
  (`scripts/check-downloads.sh`) fails naming `path:line` for a `curl` invocation without that flag
  set, and `task check:no_script_passes_echo_a_backslash` (`scripts/check-echo.sh`) for an `echo`
  in a script that gets a backslash, which the forge's dash reads as an escape and this host's bash
  does not (`story:ci-downloads-retry-every-error`).

## [0.50.0] - 2026-12-01

### Added

- The setting `database_transaction_timeout` sets a PostgreSQL store's transaction bound, the
  server's idle timeout of its sessions and each store operation's deadline, in whole seconds from
  1 to 10, 10 by default; a value outside that range exits 1 naming it before anything connects.
  `spindle_kernel::Database::transaction_timeout` carries it, and `PostgresStore::open` refuses a
  bound outside 1 s to 10 s. It is for tests: the PostgreSQL lane's paused-leader case runs it at
  3 s and so waits 7 s less (`story:postgres-lane-lease-case-headroom`).

### Changed

- In a split run, a view that reads an entity owned by a component in another process, as its
  source or through a reference (a related field or a filter path), is refused by name before any
  row is read, whatever the stores hold: `unsupported: view <view> reads <entity>, owned by
  component <component>, which runs in another process`. Its route answers `501` with that text
  where it answered rows, an empty list or a `501` naming the wrong cause. `run --component` and
  `admit --component` print one `not served` line for each such view; `run --front` prints them,
  lists the view `"served": false` in `GET /api/served`, and passes the component's `501` on. One
  process reads every view as before. `spindle_host::reads_reaching` makes the check, and a
  surface made `Surface::reaching` marks such a view `Unserved::Host`
  (`story:cross-component-view-refused`).

## [0.49.0] - 2026-12-01

### Added

- `run --front` serves a split run's whole surface from one process: it runs no component, serves
  every command and view route of the components reached over the network, and forwards each
  request on a thread of its own to the component's ingress at `SPINDLE_INGRESS_OF_<COMPONENT>`
  with the token of `SPINDLE_SETTING_INGRESS_TOKEN`, a missing one exiting 1 naming each. It
  proves the caller with a served run's caller flags and refuses an unproven or ungranted request
  itself; the caller goes on in `Spindle-Caller` beside the secret of `--front-secret`, which
  `run --component --trusted-caller-header Spindle-Caller --trusted-caller-secret <FILE>` trusts
  (`--trusted-caller-header` and `--trusted-caller-secret` are now taken with `--component`;
  `--trusted-caller-secret-header` stays refused there, exit 2). The answer is the component's
  status and body bytes up to 16 MiB; an unreachable component answers `503` `committed: false`,
  one that gave no answer `502` `committed: "unknown"`, and one whose answer is over 16 MiB `502`
  naming that limit (`committed: false` for a view). `GET /api/model` and `GET /api/served` are answered by
  the front, every other console route `501`; a flag that needs a host in the process exits 2
  with `--front`. `spindle_ingress::Listener::bind_on`, `Exchange::path`, `Exchange::answered_as`
  and `Exchange::reply` serve it (`story:front-ingress`).

## [0.48.0] - 2026-12-01

### Added

- Bounds that were fixed in code are read from where their owner already reads its settings, each
  keeping its default: the ingress's body read time (`Limits::body_read`, 10 s); a component's
  settle bound (`spindle_host::LinkSettings`, 10 s and the 5 s link write bound; the setting
  `settle_within`, `SPINDLE_SETTING_SETTLE_WITHIN`, whole seconds, at least 1); an `[http.<name>]`
  call's longest pause between two posts of one event (`backoff_cap_ms`, 5000, 1 to 60000); a
  caller-token mapping's key-set fetch bound (`fetch_seconds`, 10, 1 to 60); and the qemu guest
  probe's `--linger <SECONDS>` (5) on `serve` and `call`. The tests that waited out those bounds
  name 1 s or less, and one case per bound holds its default. `ess/`'s conformance suite is
  synthesised once per test run, not per test: the first test process builds it under an
  exclusive file lock into `target/` and publishes it by `rename` under the digest of its sources,
  and the conformance tests and `conform` cases on `ess/` read it. The same holds for the two
  copies of `ess/` the `conform` cases write and for ESS's synthesis of `ess/` the kernel's
  placement cases read, and the 100,000-event view read case times the whole-feed scan once
  (`story:test-step-headroom`).
- `run --component` keeps the component's state across runs and delivers, after a restart, the
  events its store committed before a crash whose `at_least_once` envelopes were not
  acknowledged. `--state <dir>` is taken with `--component` where `store.durable` is bound to
  `sqlite` (`<dir>/<component>.sqlite`, the directory locked as a served run locks its own); with
  `postgres` the component's tables are opened from the `database_*` settings (`database_lease`
  is refused). The store keeps a delivery cursor in its own log (`Store::delivery_position`,
  `Store::delivered`), saved once a call settled with nothing staged or unacknowledged; on start,
  once every link is up and before the ingress reads ready or a tick starts, the component stages
  the events committed after it again for its `at_least_once` bindings only (`Sender::restage`)
  and waits until they settle. A store with no cursor yet saves its head and replays nothing; a
  served run on a store holding a cursor keeps it too, and `state move` leaves it behind. An
  `at_most_once` event not sent before a crash is lost, and a restart starts each periodic binding
  anew. The replay settles its whole backlog under one `settle_within` bound
  (`story:committed-events-survive-restart`).

### Changed

- `spindle-kpi take` and `spindle-kpi check` (`task kpi:take`, `task check:kpi`) refuse with
  exit 2 a measurement directory that does not exist or holds no measurement of a figure of their
  lanes and job, of either kind; the refusal names the directory, the lanes and the job, and says
  that a directory downloaded for a run on a build node sits in the tree, outside `target/` and
  outside every path `.gitignore` names. A lane the call does not hold refuses nothing. `take`
  ends with `kpi: take: <dir>: <n> figures of lanes <lanes> measured, <w> taken into the
  baseline`, so a take that changes nothing still names what it read
  (`story:kpi-take-refuses-an-empty-measurement`).
- `test.workspace.step_ms` is seeded from 20 Gate attempts of one commit: 58.1 to 87.0 s, median
  65200 ms (was 76299 ms), band 51 % (was 40 %), so its edge moves from 106.8 s to 98.5 s under
  the 120 s budget; the wider band carries `approval-record:wave54-approval`
  (`story:test-step-headroom`).

## [0.47.0] - 2026-11-30

### Added

- The Gate, macOS and Build documentation jobs hold their own wall time against
  `kpi/baseline/ci.json`: a first step writes the job's start, and a step "Hold the job's wall
  time" records `ci.<job>.wall_ms` and runs `spindle-kpi check --job <job> --lane ci` (the last
  step of the Gate and macOS, the last before the upload in Build documentation). A run whose Rust
  cache was not restored by its exact key prints `not held: cache miss` and holds nothing.
  `scripts/kpi-ci-span.sh` reads a job's span from the step times of the jobs API into the runs
  file `task kpi:seed` reads. The bands follow the rule of `task kpi:seed`: the Gate's is rebanded
  from its seed of 20 `main` runs that restored the cache, macOS's from its 31 such runs, and
  Build documentation's is seeded from 20 attempts of the pull request's own job, run
  46411284374 (`story:kpi-ci-job-figures`).

- A sampled key figure's band holds the spread its runners already showed: `task kpi:seed` sets it
  to one and a half times the seed's largest deviation from its median,
  `ceil(150 * max(max - median, median - min) / median)`, and refuses a runs file of fewer than 20
  runs. `task kpi:reband FIGURE=<id>` applies the rule to a figure's committed spread without new
  runs; a wider band needs `AUTHORIZED_BY=<decision id>`, which it writes into the baseline entry.
  Both refuse a decision the entry already carries, which `task check:kpi` would read as none.
  The committed bands are moved to the rule under `approval-record:wave53-bands`: the test step
  27 to 40 %, the slowest test 74 to 111 %, the PostgreSQL run 23 to 35 %, the test build 39 to
  59 %, the docs build 175 to 258 %, the Gate's wall time 15 to 22 % and macOS's 40 to 59 %.
  The test step of pull request 146's Gate (103033 ms against the band 20601 ms of 76299 ms) now
  passes; the edge is 106819 ms (`story:kpi-sampled-band-holds-runner-spread`).

## [0.46.0] - 2026-11-30

### Added

- `task check:kpi` holds the build figures against `kpi/baseline/build.json`: the time of the
  Gate's test build, timed without a bound into a file of its own and compared on CI within the
  band seeded from 20 `main` runs, and the packages of `Cargo.lock` and the names it lists more
  than once (another version or another source), exactly (a dependency that adds a package or a
  second version fails the Gate). `scripts/within.sh none` times and records a command without a
  bound; `spindle-kpi measure lock` reads the lock, and `task kpi:measure:build` runs it in
  `task check` (`story:kpi-build-figures`).

- Build documentation holds two of its step times against `kpi/baseline/docs.json`: the
  generated-page check and the docs build (`npm ci` and `npm run build`, now under a bound of 180 s
  and a step timeout of 4 minutes) are timed by `scripts/within.sh`, recorded, and compared by
  `spindle-kpi check --job docs --lane docs` after the provenance step. A new untimed step "Build
  the page generator" compiles `spindle-docs` first, so the page check (now under a bound of 60 s)
  times generation alone and a cold cache cannot fail it. The bands are seeded from the 15 warm runs
  since the cache landed (generation in milliseconds, read from their logs) and from the 44 runs of
  the build since 2026-11-29, each widened by one second (`story:kpi-docs-figures`).

## [0.45.0] - 2026-11-30

### Added

- `task check:kpi` holds the test figures against `kpi/baseline/test.json`: the Gate's tests run
  and skipped as ignored, exactly (a lost test or one more ignored fails the Gate), the wall time
  of its test step and its slowest test, and the wall time of the PostgreSQL run, which
  `task check:postgres` now holds itself; the three times are compared on CI within the bands
  seeded from 20 `main` runs. `scripts/within.sh` writes its wall time in milliseconds into the
  file `WITHIN_RECORD` names, and `spindle-kpi measure nextest-list` and `measure junit` read a
  nextest list and a JUnit report (`story:kpi-test-figures`).

### Fixed

- A view read that leaves out an `Optional` parameter its filter compares with
  (`session_id == param.session_id`, no `session_id` sent) is refused `400` where every row the
  read leaves undecided is so only without it (sending it decides the row), whatever order the
  rows come in, as a refusal of the read's parameters (`HostError::Parameters` from
  `Host::list_with`), on the memory, SQLite and PostgreSQL stores. The refusal names the parameter
  and the two guarded forms of the filter: `{all: [defined(param.session_id), …]}` answers no rows
  without it, `{any: [{not: defined(param.session_id)}, …]}` every row. Before, the read was
  answered `501`, "not implemented". ESS's interpreter refuses the read too, so conformance is
  unchanged; only the HTTP status departs from the `501` it maps every unknown filter to. A row
  the filter decides without the parameter is answered, a source without rows answers `200` with
  none, a parameter only `contains`, `starts_with` or `ends_with` reads is neither named nor
  guarded, and a filter unknown for another cause on any row (an `Optional` field the row does
  not hold, a quantifier over one) stays `501`. `Host::view`, which reads one row and carries no
  parameter, names only the guarded forms (`story:view-filter-on-an-omitted-parameter`).

## [0.44.0] - 2026-11-30

### Added

- A served `run` started by a cloudspec-generated Kubernetes deployment posts the events the
  deployment names: `CLOUDSPEC_ESS_EVENTS_URL` with `CLOUDSPEC_ESS_EVENTS` (a comma list of
  qualified event names, or `*`) and an optional `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS` for one
  consumer, or `CLOUDSPEC_ESS_EVENTS_CONSUMERS` with `CLOUDSPEC_ESS_EVENTS_<NAME>_URL`, `_EVENTS`
  and `_TIMEOUT_MS` for each of several. Each consumer is posted as an `[egress]` entry is, as its
  own call `cloudspec-events` or `cloudspec-events-<name>` with its own order, retry and saved
  position, so a failing consumer holds back only itself. `CLOUDSPEC_ESS_STATE_DIR` keeps the
  run's SQLite state where `--state` is not given; on a `memory` or `postgres` binding it is named
  on stderr and ignored. Both forms together, a half-set consumer, a refused name or timeout, a
  variable with `--stdin`, `--scenario` or `--component`, and a document call of a consumer's name
  exit 2; a URL off loopback over `http://` exits 1; an event no component publishes, or one kept
  in `memory`, exits 3. Before, each of these variables was named on stderr and ignored.
- The release workflow holds the sizes it is about to publish against `kpi/baseline/artefact.json`
  before anything is pushed, signed or uploaded: a new `kpi` job records the published
  `b10x-spindle` of each of the five targets, the two UI bundles and, when the image was built,
  each image's uncompressed size, and checks them against the release before; `image-push`,
  `image-manifest`, `sign` and `publish` need it. It runs on the release pull request too
  (`Cargo.toml` and `kpi/baseline/artefact.json` join its paths), so the sizes are taken in before
  the tag; a backfill takes `baseline_from_main` to hold a tag against `main`'s baseline
  (`story:kpi-release-artefact-figures`).
- The Gate counts the runtime cost of two fixed workloads exactly, the same on every run, and
  `task check:kpi` holds it against `kpi/baseline/runtime.json`: rally's match and a fixed run of
  notes on a manual clock, each its commands, host turns, store rows and bytes written,
  allocations and calls on its stores (reads included), and rally's envelopes and their frame
  bytes, first sends only (a redelivered envelope is not counted); and the log calls of renewing
  24 rows in one bulk write. A rise of any of them fails the Gate (`story:kpi-runtime-figures`).
### Fixed

- `spindle-kpi check` raises `improved-not-taken` for an exact figure with a band only when the
  value is better than the baseline by more than that band, as for a sampled figure; a figure with
  band 0 still raises it on any improvement. Before, the release image sizes (exact, 1 %) failed
  the release workflow's `kpi` job on a build a few thousand bytes smaller than the last one.
- An `updates:` outcome whose `sets:` writes the subject's identity (ess/23) re-keys the row in
  `run`, `play`, `deploy` and `conform`, as ESS's interpreter does: the row comes to rest under the
  identity written with every other field, and the old identity names nothing. Before, the command
  was taken but the row stayed under the old identity holding a field named like its identity. Its
  `affects:` entries apply to the state after the re-key, so an `each:` element naming the new
  identity updates or removes the moved row. The removal and the creation commit in one write
  group, so a row created under the new identity in between refuses the command with the store's
  conflict and writes nothing (`story:an-update-that-writes-the-identity-moves-the-row`).
## [0.43.0] - 2026-11-30

### Added

- A value source that reads a field or the state of a row through a reference stored on the
  subject (`{related: {via: <field>, field: …}}`, such as the caller of the campaign an item's
  `campaign_id` names) runs in `run` and `conform` in `sets:` and event payloads, as ESS's
  interpreter reads it: one hop, the reference as the subject row held it before the outcome, and
  on a `creates:` branch the input the branch fills the field from, the named row as the store held
  it then. An absent `Optional` reference leaves the value absent; a reference that names no row
  gives `no_value` and nothing is written. Before, it was refused `unsupported: the value source …
  of the row subject.<field> names`; a chain that starts at the subject, and the read in an error's
  fields, stay refused (`story:value-source-through-a-stored-reference`).

### Changed

- **Breaking:** a served `run` answers `GET /__spindle/live` and `GET /__spindle/ready` without a
  caller in every caller mode, `--trusted-caller-header` included: without the proxy's secret,
  off loopback too, so a Kubernetes `httpGet` probe works behind the trusted proxy instead of
  falling back to `tcpSocket`. `GET /livez` and `GET /readyz`, the paths cloudspec's
  `ess_runtime` contract names, answer as aliases of the two, unrecorded and uncounted.
  `/__spindle/seed`, every other route under `/__spindle/`, the console routes and the model's
  routes keep their guard; under `--tls-client-ca` the handshake still covers every path. A model
  whose binding serves a route at `/livez` or `/readyz` is refused before listening from now on,
  and a templated route such as `GET /{id}` no longer takes `livez` or `readyz` as a value. The
  release's `image-answers` check asks `/__spindle/live`, `/livez` and `/readyz` `200` without the
  secret and `/__spindle/seed` `403` without it and `200` with it.
- A view read refused `501` because its filter compares an `Optional` field the row does not hold
  (`session_id == param.session_id`) now names the guard that answers the rows, where that
  comparison is the whole filter (`{all: [defined(session_id), session_id == param.session_id]}`)
  or a conjunct of its top-level `all:` (`defined(session_id)` as one more term). The read stays
  refused, as ESS's interpreter refuses it; under `any:`, `not:`, a quantifier or deeper nesting,
  and for a parameter left out or a `now` with no clock, the text is unchanged. The page on view
  filters names the `defined` guard.
- **Breaking:** a `Decimal` is read and written on the wire as the decimal string ESS publishes
  (`"12.50"`, ESS's grammar `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`), as ESS's generated Go and
  TypeScript clients read and write it. A command input admits the string at any depth (a
  newtype, a `List` element, a `Map` value, a struct member, a union's payload) and still a JSON
  number; the string is held as the number that text parses to, so the stored form, ranks,
  identities and the conformance comparison, which keeps sending numbers, do not change. A
  string outside the grammar (`"1e2"`, `"01.5"`, `".5"`) is refused `400` naming the field.
  Departing from ESS's interpreter, which reads a `Decimal` as a number only. Every `Decimal`
  spindle writes on HTTP is the string: view rows, plain and aggregate (an `avg` in Rust's
  shortest round-trip spelling), a command's response, error fields and published payloads,
  the console's event list and instance history, and the egress webhook's `fields`. The string
  is the decimal text of the value, not the spelling sent: one text per binary64, the text
  serde_json writes for that binary64 as a JSON number, as ESS's interpreter answers it
  (`"12.50"` sent is `"12.5"`). An integral value carries `.0` whatever its spelling (`"100"`,
  `100` and `1e2` are `"100.0"`, an aggregate's `13` is `"13.0"`), an integer no binary64
  carries is the one it rounds to (`9007199254740993` is `"9007199254740992.0"`), and where the
  text would hold an exponent it is ESS's exact text (`1e20` is `"100000000000000000000"`). A
  header an outcome reads from a `Decimal` input carries the same text. Breaks a
  client that read a `Decimal` from an answer as a JSON number, and every receiver of the egress
  webhook: the body's format is now `spindle-egress/2`, its shape otherwise unchanged
  (`story:command-input-decimal-text`).
- `run` reads the `CLOUDSPEC_ESS_*` variables a cloudspec-generated Kubernetes deployment sets:
  `CLOUDSPEC_ESS_SYSTEM_DIR` as `<SPEC>`, `CLOUDSPEC_ESS_PORT` as `--port`,
  `CLOUDSPEC_ESS_CALLER_HEADER` as `--trusted-caller-header` and `CLOUDSPEC_ESS_SECRET_HEADER` as
  the new `--trusted-caller-secret-header` (the header the proxy's secret arrives in,
  `Spindle-Proxy-Secret` by default; `Surface::secret_header` in `spindle-ingress`), each a flag's
  default that the flag given wins over. A set variable counts as its flag, conflicts included:
  with `CLOUDSPEC_ESS_PORT` set, `run --stdin`, `--scenario` and `--component` exit 2 naming
  `--port`. `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` is the proxy's secret in place of
  `--trusted-caller-secret <FILE>`, checked as the file is; `CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER`
  is not read and, set without a caller header, exits 1; every other `CLOUDSPEC_ESS_*` variable
  is named in one stderr line and ignored. With `--stdin`, `--scenario` or `--component` the token
  exits 2, as the secret file does. Neither header may be one no proxy forwards as it came or the
  listener reads itself (`Connection`, `Transfer-Encoding`, `Content-Length`, `Host` and the
  like): `Surface::proving_callers` and `Surface::secret_header` refuse it, and `run` exits 1.
  `deploy`'s process launcher hands its instances no `CLOUDSPEC_ESS_*` variable of its own.
  `run --help` lists the variables; the gate's, the PostgreSQL lane's and the macOS lane's test
  commands unset them (`story:run-reads-cloudspec-environment`).

### Fixed

- The test step of `task check` (`check:the_tests_pass_within_the_budget`) runs the default
  profile's 8 test threads wherever it runs, and so ends within its 120 s on a busy build node.
  slot gives a job on a build node `NEXTEST_TEST_THREADS` equal to the node's free cores when the
  job starts, which beats the profile's `test-threads`; on a busy node that was 1 or 2, and the
  step's 2640 tests, about 700 s of test time of which under 300 s is CPU, ran 156 to 347 s. The
  step, `check:macos` and `check:vm` now drop that variable, as `check:postgres` already did,
  and `scripts/gate-scripts.adversary-test.sh` refuses a nextest run of the Taskfile that keeps it.
  On the build node at load 43 to 54 of 32 CPUs, the step took 347 s before and 94 s after.
  The two seeded walks of `explore::` compile `ess/` once per test instead of once per target
  they open (two or three per seed): 14.3 s and 12.8 s before, 6.3 s and 4.7 s after.
- `BrowserStore` no longer loses the writes of a handle opened while a dropped handle's writes
  on the same database were still queued. In Firefox the new connection could be handed a stale
  key generator for the `events` object store; an event it then recorded took a key an event of
  the dropped handle already held, and that write, and every write after it on the handle,
  aborted with a `ConstraintError` nobody read once the handle was dropped too, so the next
  reopen read the database without them. `BrowserStore::open` (and `open_apart`) now waits until
  the last write of every handle of its global scope dropped on that database has settled before
  it opens a connection. The seeded adversary case failed this way now and then on a loaded
  machine; `adversary::a_chain_of_reopens_each_after_an_unflushed_write_keeps_every_write` reopens
  after each of 100 unflushed writes.

## [0.42.0] - 2026-11-30

### Added

- `spindle-kpi` (`crates/spindle-kpi`) records every key-figure measurement and holds it against
  the committed baseline: `record` writes `target/kpi/measured/<id>.json` with its commit and CI
  run; `task check` removes that directory first and runs `task check:kpi` last, which fails on a
  figure worse than its band, an improvement not taken into the baseline, a missing or stale
  measurement, a baseline worse than on the compared revision without `authorized_by`, and a lane
  whose enum, catalogue and baseline disagree; `task kpi:take` and `task kpi:seed` write the
  baseline. No lane has a baseline yet, so the check holds nothing today.

### Changed

- `run --component` answers a component's external causes as a served `run` answers them: a cause
  the environment binds to an `[http.<name>]` call is asked of that call, and `--decisions`,
  `--answer-default` and the environment's `[decisions]` table answer the others; before, it
  refused every external cause and clap refused both flags beside `--component`. Only the calls
  the component's own causes are bound to are checked and their secrets read. A cause nothing
  answers exits 1 before listening, with the host's message, "this host answers no external
  cause". `play --component` still refuses every external cause and a `[decisions]` table. The
  `run` help says that a call blocks the component for up to its `timeout_ms`, at most 30 s, while
  a peer waits at most 10 s for what its command led to there, and that a view read waits behind
  a call too. On SIGINT or SIGTERM a call under way is given up, its command failing as
  undecided, and the process exits 130 or 143 within the launcher's 5 s grace instead of after
  the call. `Host::component_deciding` opens a
  component with a decider (`story:run-component-answers-external-causes`).
- `deploy` launches each placed instance as `b10x-spindle run <spec> --environment <file>`, its
  component in `SPINDLE_COMPONENT`, instead of `play`, so a placement of any specification runs
  under `run --component`: its periodic bindings start from the instance's `host_context_<field>`
  settings and a request waits until every link is up. An instance answers only the external
  causes the environment binds to an `[http.<name>]` call. A deployed rally no longer opens or
  plays a match: `examples/placements/rally-processes.toml` gives `rally-table-0` the setting
  `host_context_match_id = "rally"`, and its tick, once a second, is refused `no-such-match` until
  a `rally.table.OpenMatch` reaches the table's ingress, so the observe page's board stays empty
  (`story:deploy-launches-any-model`).

### Fixed

- A leader on PostgreSQL with `database_lease` renews its leases a fifth of the lease after the
  take that won them began, at once where the take took longer, as on a busy server or behind a
  row lock. Before, the first renewal came a fifth of the lease after the takes ended, so a run
  whose takes and store opening took two thirds of the lease began serving with its first
  component's lease not known still held: its egress printed "cannot read the store" and posted
  nothing until that renewal landed, and a request waited for it.

## [0.41.0] - 2026-11-29

### Added

- Spindle's specification declares its own key figures: the types-only domain `spindle.kpi`
  (`ess/domains/kpi.yaml`: lane, job, direction, kind, unit, tolerance, spread, and the catalogue,
  baseline and measurement documents) and one enum `spindle.kpi_<lane>.Figure` per lane
  (`runtime`, `test`, `build`, `ci`, `artefact`, `docs`), 35 figures in all, each with its entry in
  the lane's catalogue `ess/kpi/<lane>.json`. `task generate:observe` also writes the Rust types of
  the documents into `crates/spindle-kpi-api`, held by the drift check;
  `check:every_fixture_answer_validates_against_its_schema` validates every catalogue and every
  `kpi/baseline/*.json` that exists, and `check:the_kpi_fixtures_refuse_what_they_must` holds that
  the schema refuses a negative tolerance, an unknown lane, job or direction, and a value that is
  not an integer.

### Changed

- CI's `macOS` job runs its test lanes with `task check:macos` under cargo-nextest instead of four
  `cargo test` lines, which killed no test and bounded no step: the tests `.config/nextest.toml`'s
  `macos` profile selects (the eight in-process packages, `spindle-cli`'s `admit::`, `conform::`,
  `run::` and `replay::` cases and the off-Linux refusals of `spindle-qemu` and
  `spindle-firecracker`, the same set as before, built for the same eleven packages and run on as
  many threads as the runner has cores) are each killed at 60 s, the run after its `--no-run`
  build fails over 120 s, and the ten slowest tests are printed. The job installs go-task and
  cargo-nextest, each checked against its pinned digest, and `task check` fails when the job runs
  `cargo test` or `cargo t`, its test step can pass or be skipped on its own, the task runs
  nextest outside `within.sh 120`, without its build, with another package set or with a key
  that lifts the bound, the filter or the threads differ, the profile sets a slow-timeout of its
  own, or one cargo-nextest archive is pinned with two digests (`story:macos-lanes-within-budget`).

- CI's `Build documentation` job restores a Rust cache (`Swatinem/rust-cache` at the commit
  `ci.yml` pins) before its first `cargo` step and runs on `ubuntu-24.04`, so "Check generated
  pages" no longer compiles `spindle-docs` and `spindle-cli` from nothing on every run (499 s of a
  557 s job on `main`). The step runs under `scripts/within.sh 660`, the slowest cold step on
  `main` plus 25 %, so a cache miss still passes, and a hang ends at its step timeout of 11
  minutes; a planning-only change still skips every Rust step.
  `scripts/gate-scripts.adversary-test.sh` refuses a `pages.yml` that runs `cargo` before the
  cache, puts the cache before the toolchain, pins it elsewhere, gives it inputs, sets
  `continue-on-error`, or runs the check outside `within.sh` or without that step timeout
  (`story:docs-page-check-cached`).

## [0.40.0] - 2026-11-29

### Added

- A served `run` and `run --component` fire the periodic bindings they host on the wall clock: the
  served run starts each once its stores are open (a run standing by, once it leads), `run
  --component` once every link is up. Each host context field a binding declares is read from the
  setting `host_context_<field>` (`SPINDLE_SETTING_HOST_CONTEXT_<FIELD>`, a placement's instance
  settings included): the text as given for a field whose type is `String` through its newtypes,
  JSON for any other, either checked against the field's type as a command's input is. A binding
  with a field unset, empty, not parsing or of another type is not started, and one stderr line
  names the binding, each such field and its variable; the run goes on. `run --component`
  prints a tick that ran as a `{"ran", "cause": "tick", "outcome"}` line; a served run prints
  nothing for it, and one stderr line for a refused tick. `--stdin`, `--scenario` and `--clock`
  fire none, and a pending tick is not kept across a restart. The served loop, `run
  --component` and `play --component` share one tick driver, `crates/spindle-cli/src/ticks.rs`
  (`story:periodic-bindings-in-run`).

- `spindle.observe.ConsolePages`, the observability console's sources and pages, declared before
  the console is built: `ConsoleSource` (one Prometheus URL, one or more model URLs), `ConsolePage`
  of a `ConsolePageKind` (`system`, `domain`, `component`, `command`, `view`, `event`, `external`,
  `store`, `request`), each with its measures, chosen from `MetricFamilies` by level, kind, unit
  and labels through `ConsoleLatencyRule` and `ConsoleErrorRule`, never by a family name. An error
  rule's values are typed by its label's enum: `status_classes` (`StatusClass`) or `results`
  (`ViewReadResult`, the values of the `result` label of `spindle_view_reads_total`), so the
  schema refuses a value the label does not enumerate. Generated into the JSON Schema,
  `spindle-observe-api` and `ui/src/api/generated`. The fixtures
  `ess/fixtures/observe/console/rally-pages.json` and `served-review-pages.json` are derived from
  the IR and `families.json` by a test that fails on a stale one (`SPINDLE_RECORD=1` writes them
  again) and whose node pages are checked against the nodes the topology's own builder answers
  (`story:console-pages-specified`).

## [0.39.0] - 2026-11-29

### Added

- Four gauges at level `queue` a served run writes of what waits: `spindle_outbox_envelopes` and
  `spindle_outbox_oldest_age_seconds`, labelled `component`, the envelopes a component staged and
  has not sent and how long the oldest has waited; `spindle_binding_unacknowledged_envelopes`, the
  envelopes of an `at_least_once` binding sent and not acknowledged; `spindle_timer_pending_ticks`,
  1 while a periodic binding has a tick pending; the last two labelled `component`, `domain`,
  `kind` (`binding`) and `name`. The scrape reads them beside the host's thread from a snapshot
  the host publishes after each publish and flush, settle, `advance`, `start` and `stop`
  (`spindle_host::queues`, `Queues`, `Reader::queues`, `Reader::clock`), only while a reader
  holds it (`Reader::without_queues`, `Host::queue_snapshots`), and writes a series from
  the first scrape that finds it non-zero, then at 0 too. `spindle_channel::Sender::publish` takes
  the staging instant, which the outbox and retry queue keep (`Sender::oldest_staged`,
  `Sender::unacknowledged_by_binding`, `Outbox::oldest`); `spindle_timer::Timer::pending_from`
  reads a binding's pending instant. `GET /__spindle/metrics/families` lists 32 families. A
  deployed run does not write them (`story:queue-families`).

- `run --component <name>` (`SPINDLE_COMPONENT`) runs one component of any specification in its
  own process, admitted on its own, its event bindings carried over `channel = tcp`, with the
  launcher contract of `play --component`: `--listen` (`SPINDLE_LISTEN`), the peers at
  `SPINDLE_PEER_<COMPONENT>`, `--link-within` (`SPINDLE_SETTING_LINK_WITHIN`), the listeners
  handed at `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD`, telemetry to `SPINDLE_TELEMETRY`, and a
  component reached over the network serving its ingress at the setting `ingress` with
  `ingress_token`; without that setting it exits 1 naming `SPINDLE_SETTING_INGRESS`. A request
  waits until every link is up, and `GET /__spindle/ready` answers `503` with `"linking": true`
  (`spindle.observe.Readiness` gains the optional `linking`) until then; however the run ends, a
  request still waiting is answered `503`. No periodic binding fires; the store is a temporary
  directory. A component with an external cause exits 1 naming each cause, before it listens:
  `run --component` and `play --component` answer none yet. `--state`, `--scenario`, `--stdin`,
  `--decisions`, `--answer-default`, `--drop-retries`, `--clock`, `--mint-seed` and every flag
  only a served run reads but `--console` exit 2 with `--component`. `--link-within` and
  `SPINDLE_SETTING_LINK_WITHIN` are checked only with `--component`, for `run` and `play`, and
  ignored without it. A link that closes exits 1 naming the peer; SIGINT or SIGTERM exits 130 or
  143. The set-up `play --component` and `run --component` share is one set of functions in
  `component.rs` (`story:run-one-component`).

## [0.38.0] - 2026-11-29

### Added

- Three histograms labelled `component`, `domain`, `kind` and `name`:
  `spindle_binding_delivery_duration_seconds` (level `binding`), from an event's envelope leaving
  the sender's outbox to its command having run at the receiving component, per binding;
  `spindle_timer_tick_lag_seconds` (level `timer`), from a periodic tick's deadline to its command
  starting, on the run's clock; and `spindle_external_answer_duration_seconds` (level `external`,
  with `source`), how long the run took to answer an external cause, an HTTP call included, per
  cause and source, the cause in `name` as the topology names it, `<command>/<outcome>`. A
  binding's `domain` is that of the command it invokes. An envelope carries
  its sending instant as the optional `sent_at_us` (microseconds since the Unix epoch, kept on a
  redelivery), and `spindle_channel::Sender::flush` takes that instant from the host's clock; an
  envelope without it, as from an older peer, or with one before the receiving host's start is
  delivered and not timed, and one after the receiver's clock records 0. The catalogue gains
  `binding.<binding>.delivery.duration_us` and `binding.<binding>.tick_lag_us`, fed by
  `Record::Delivered` and `Record::TickLag` (`Sink::delivery`, `Sink::tick_lag`), so the control
  process of `deploy` writes the two as well (17 families); the external answer is the served
  run's alone. `GET /__spindle/metrics/families` lists 28 families, and the
  `spindle.observe.MetricLabel` description counts 28. `FRAME_LIMIT`'s derivation counts 720
  histograms and 3,500 counters (`story:binding-external-timer-durations`).

### Fixed

- `deploy` no longer loses an instance to a port another process takes between the control
  process's choice of the address and the instance's bind. The control process binds each
  instance's link listener and, for a component reached over the network, its ingress itself and
  holds them until it launches the instance, which gets them on descriptors 3 and 4
  (`SPINDLE_LISTEN_FD`, `SPINDLE_INGRESS_FD`; `ProcessLauncher::hand`,
  `spindle_target::inherited_listener`); an instance not run has its listeners closed. Before
  planning, the control process raises its soft limit on open descriptors to its hard limit, and
  refuses a placement whose held listeners still do not fit, before binding any, naming the
  instances, the descriptors needed and the limit (`ControlError::Descriptors`). `play
  --component` and the control tests' fixture serve on the handed
  listeners (`Listener::serve_guarded`) and refuse one listening elsewhere than the planned
  address, naming the descriptor and both addresses; started by hand, without the variables, they
  bind as before. `control::a_taken_ingress_address_fails_naming_the_exit_and_the_bind` becomes
  `control::a_taken_ingress_address_still_answers` (`story:control-binds-instance-listeners`).

- The VM launchers read the exit the guest init reported when the guest kernel writes a message
  onto the serial console inside init's report line (`spindle-init: exit code=0[    6.041287]
  net eth0: …`), which read as a guest that reported nothing. The new module
  `spindle_target::console` removes the kernel's records (`[`, spaces, digits, `.`, six digits,
  `]`, through the first line end after it in the console as written; a record prefix inside a
  record is part of it) in one pass linear in the console's length, and maps each kept byte back
  to the console as written. `spindle_qemu::reported_exit` takes the last report of the console
  without them and looks for `Kernel panic` in the console as written from the report on; the
  Firecracker launcher reads its status lines as before and, where they give none, the lines
  without kernel records (`spindle_firecracker::guest_status_on`). The QEMU cases read the
  guest's lines without kernel records too. The guest init writers are unchanged
  (`story:qemu-exit-report-interleaved`).

## [0.37.0] - 2026-11-29

### Added

- The control process of `deploy` answers `GET /__spindle/metrics` with its instances' samples
  as Prometheus text and `GET /__spindle/metrics/families` with their families, both behind its
  token and `Host` check. It writes the 15 families a telemetry frame feeds (commands, failures,
  command and decision durations, events, bindings, retries, timer ticks, store rows, bytes, reads
  and appends, view reads, view read durations and rows returned), every series per command and
  with `placement`, the placement's instance id, as its last label (not `instance`, which
  Prometheus sets itself on every scraped series); an instance is written at the counts of its
  frame of the highest sequence, which the control process keeps past the 15-minute window, so
  an older frame read late lowers no count, and an instance without a frame has no series. A
  frame's values are matched to the catalogue by name: one the catalogue lacks is skipped, as is
  a histogram with other bounds, and a histogram with more counts than bounds is written as one
  series, the counts past the last bound added to its `+Inf` bucket. The served run's
  other families stay with it. `spindle_ingress::deployment_exposition` and
  `deployment_families` write them from each instance's catalogue and frame; the
  `MetricFamilies` and `MetricLabel` descriptions name the control process and `placement`
  (`story:control-process-metrics`).

### Fixed

- The QEMU case `two_qemu_instances_reach_each_other_over_tcp` no longer fails when the calling
  microVM powers off before the serving probe has the acknowledgement of its reply. The guest
  test binary `spindle-qemu-probe call`, once it has the reply, reads to the server's end of
  stream, sends its own and waits until the server acknowledges it (at most 5 s), then prints
  `end of stream acknowledged` or the reason it was not, and ends OK either way; `serve` is
  unchanged. No product crate changes (`story:qemu-pair-reply-acknowledged`).

- The deadline case of the concurrent-reads tests checks when each block began, not the run's
  total time, which a loaded runner overshoots (`story:concurrent-reads-deadline-case-steady`).

## [0.36.0] - 2026-11-29

### Added

- Three metric families at level `view`, labelled `component`, `domain`, `kind` (`view`) and
  `name`: `spindle_view_reads_total`, the reads of each view by `result` (`answered`, or `refused`
  once the view was found); `spindle_view_read_duration_seconds`, how long each read took,
  answered or refused; and `spindle_view_rows_returned_total`, unit `rows`, the rows each answered
  read returned (a page's rows, not its total). `Host::view`, `Host::listed_with` and
  `Reader::listed_with` record each read once on the component that owns the view's source
  (`spindle_telemetry::Record::Viewed`, `Sink::viewed`, `ViewRead`); the catalogue gains
  `view.<View>.answered`, `.refused`, `.rows_returned` and `.duration_us` under the source `view`.
  A read of a view the run does not have is not counted. The runtime's own reads are not client
  reads: `play` and a deployed component read the match on each tick through the new
  `Host::view_uncounted`, so `play` prints no `view.` counter. A request whose query value does
  not parse is refused 400 before the host reads and is not counted; `rows_returned` counts the
  rows the host read, which a `single`-form route answers as one.
  `GET /__spindle/metrics/families` lists 25 families, and the `spindle.observe.MetricLabel`
  description counts 25 and names `result` among the labels whose values Spindle defines
  (`story:view-read-families`).
- A CI job, `Firecracker VM`, on `ubuntu-24.04`, runs `task check:vm` and prints every VM case's
  result and time and the ten slowest tests. It is not a required check. `task check:vm` runs the
  new `task vm:firecracker` first: it fetches Firecracker 1.18.0 and a guest `vmlinux` 6.18.62
  from Firecracker's CI files into `target/firecracker/`, checked against the sha256 values in
  `scripts/firecracker-pins`, and the test command sets `SPINDLE_FIRECRACKER` and
  `SPINDLE_FIRECRACKER_KERNEL` to them over any value of the caller. A failed fetch does not stop
  the test step, so the QEMU cases still run; `firecracker-fetch.sh --check` after it fails
  `task check:vm` (`story:firecracker-vm-cases-measured`).

### Fixed

- The Firecracker case `a_rally_component_placed_on_a_firecracker_target_runs_within_its_ceiling`
  places its guest on a 384 MiB ceiling instead of 192 MiB: its 44.8 MiB guest root needs 199 MiB
  (3 × the initramfs + 64 MiB), and the launcher refused it before it booted. The case
  `a_dropped_vm_in_a_deep_state_path_leaves_no_process_and_no_api_socket` holds the launcher's
  network namespace open while it looks for processes left in it, so the namespace's inode number
  is not reused by a namespace another VM test makes meanwhile, and the failure names each
  process's command line (`story:firecracker-vm-cases-measured`).
- The cases that run `task check:vm` with a `cargo` stub stub `sh` for
  `scripts/firecracker-fetch.sh` too, so they fetch nothing over the network
  (`story:firecracker-vm-cases-measured`).

## [0.35.0] - 2026-11-29

### Added

- `spindle_admission_duration_seconds`, a gauge at level `admission` labelled `component`: how
  long each component's admission took when `run --observe` started, one sample per component, in
  whole microseconds rounded up. It does not move after the start. `GET /__spindle/metrics/families`
  lists it, and the `spindle.observe.MetricLabel` description counts 22 families. A host opened
  through `Host::new`, `Host::supplied` or `Host::admitted` times no admission and writes no
  sample; `spindle_host::Reader::admission_durations` reads the durations
  (`story:admission-durations`).

### Fixed

- The QEMU case `a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report` no longer
  compiles a guest helper with `rustc` in its body: its guest runs the new subcommand
  `spindle-qemu-probe rawbyte`, which writes `guest log: caf\xe9` and exits 0, from the probe that
  `task vm:guest-binaries` builds once for every VM test (`story:qemu-console-helper-built-once`).
- The QEMU case `no_process_outside_the_launcher_receives_the_vm_network` takes about 6 s instead
  of about 34 s: its guest tries to connect for 3 s (`call --within 3`) instead of 30 s, and the
  sniffer listens until the microVM exits or 15 s have passed, instead of 40 s. A QEMU started
  outside the launcher's namespace still fails it (`story:qemu-network-isolation-case-fast`).
- `task check:vm` runs the VM tests of `spindle-qemu` and `spindle-firecracker` with
  `cargo nextest run --run-ignored all` on the default profile instead of `cargo test`, which
  killed no test and stopped at the first failing test binary: a VM test that hangs is killed at
  60 s and counted as failed, every test runs whatever fails before it, the run after its
  `--no-run` build ends within 120 s, and the ten slowest tests are printed. The waits of each VM
  test add up to at most 55 s: `BOOT` and `BOOT_TIMEOUT` 45 s instead of 90 s, the rally's
  `MATCH_WITHIN` 45 s instead of 180 s with `PLAYER_ENDS_WITHIN` 10 s instead of 60 s under it,
  the QEMU orphan case's pid wait 40 s instead of 180 s and the Firecracker killed-launcher case's
  helper wait 40 s instead of 60 s; a test that waits for several microVMs, frames or matches in
  turn gives them one deadline (`story:vm-tests-under-the-runner-budget`).

## [0.34.0] - 2026-11-29

### Changed

- `spindle_http_request_duration_seconds` is labelled `method`, `route`, `domain`, `kind` and
  `name`: beside the method and route template, the domain, kind (`command` or `view`) and
  qualified name of the operation a request routed to, so ingress time splits by command or view.
  An unrouted request has an empty `route`, `domain`, `kind` and `name`; a request to the console has the `kind`
  `console` and an empty `domain` and `name`. `--observe-series aggregated` writes `domain` and
  `name` empty, as for every family. Queries on `{method, route}` still match; summing over the
  new labels gives the series of before. The `spindle.observe.MetricLabel` description counts
  the 21 families now specified with the vocabulary
  (`story:request-histogram-operation-labels`).

### Fixed

- `spindle-qemu-probe serve` exits once the caller has acknowledged its reply and its close
  (`SIOCOUTQ` reads 0, at most 5 s; after that it fails and names the caller) and no longer
  waits for the caller to close the connection: nothing sends a lost close again once the
  caller's guest has powered off, and the server failed after 30 s.
  The QEMU tcp pair case waits for both microVMs under one 50 s deadline, and each of its
  assertions prints both consoles, both `qemu.log` files and each microVM's boot and exit times
  (`story:qemu-tcp-test-intermittent`).
- `spindle-kernel` and its tests build without a warning with the `postgres` feature alone and
  with the `sqlite` feature alone; with `postgres` alone the library failed on a constant gated on
  `sqlite`. `task check` runs `check:the_kernel_builds_on_one_backend`, a clippy run of each
  feature set, so a break of either shows in the gate (`story:kernel-single-backend-features-build`).
- A read of a PostgreSQL store's reading handle that waits for the feed to answer the store's own
  writes holds no turn while it waits: each question it asks the server takes a turn of its own,
  and the read after the wait another. A read, scan or position check in line behind a read an
  older write transaction holds back, up to the 120 s ceiling, so no longer fails at the 30 s wait
  for its turn; with `database_pool = 1` one held-back read no longer blocks every other read of
  the handle (`story:feed-turn-wait-under-long-hold`).
- `task check:vm` builds the static musl guest binaries of both launchers once, release and
  stripped, before the VM tests (`task vm:guest-binaries`, which runs alone too), and sets
  `SPINDLE_GUEST_BIN_DIR` on the test command to where they are, over any value of the caller. The
  VM tests of `spindle-qemu` and `spindle-firecracker` no longer start a nested `cargo build`:
  they read the binaries from `SPINDLE_GUEST_BIN_DIR` (default
  `target/x86_64-unknown-linux-musl/release`), do not check that they are current, and fail naming
  the missing path and `task check:vm`. `StaticBinaries::build` and `BuildError` of
  `spindle-qemu` give way to `StaticBinaries::locate` and `MissingBinaries`; the QEMU guests are
  release builds now, like the Firecracker ones (`story:vm-guest-binaries-built-by-check-vm`).

## [0.33.0] - 2026-11-29

### Added

- `GET /__spindle/metrics` times the decision and the store apart from the whole command:
  `spindle_command_decision_duration_seconds` is the kernel's decision of each command with the
  time its stores took during the call left out, `spindle_store_read_duration_seconds` each load
  and scan of an entity, and `spindle_store_append_duration_seconds` each write a store landed
  (a group's time shared between its writes; `kind="event"` for each event of a write without a
  row), all three labelled `component`, `domain`, `kind` and `name` from the label vocabulary, with
  `domain` and `name` written empty by `--observe-series aggregated`.
  `spindle_command_duration_seconds` is unchanged. Each instance's catalogue gains the
  histograms `command.<Command>.decision.duration_us`, `store.<Entity>.read.duration_us`,
  `store.<Entity>.append.duration_us` and `event.<Event>.append.duration_us`, and the telemetry
  port the records `Record::Stored` and `Record::Decided`, each with the instant its call started,
  and `Record::StoreTime`, the time of a store call that lands no sample (a refused write, a write
  of nothing, a count), which the decision leaves out too (`story:store-and-kernel-durations`).

### Fixed

- `run` reading stdin without `--state` removes its temporary state directory on SIGINT or
  SIGTERM in every run, and exits 130 or 143. A signal that came while the store was still
  opening, up to about 10 ms after the line "state is kept in", left the directory behind with
  the database file or SQLite's journal, WAL or shared-memory file in it: the signal thread
  removed the directory while the open went on creating those files beside the removal. The
  signal now waits for the open to finish, and the open never starts after the removal; 28 of
  50 runs of the reproduction left the directory before the fix
  (`story:stdin-sigterm-cleanup-steady`).
- `run` reading stdin without `--state` removes its temporary state directory on SIGHUP too (its
  terminal closed or its SSH session dropped) and exits 129. Before, SIGHUP ended the run by its
  default action and left the directory holding the database file and its WAL and shared-memory
  files, although the run prints that the state is removed when the run ends
  (`story:stdin-sigterm-cleanup-steady`).
- A PostgreSQL feed read (`GET /api/events`, the events head, an egress lane's read) whose
  store's own write an older write transaction on the server still holds back keeps waiting, up
  to 120 s in all, instead of failing after 30 s; with no older transaction holding it back it
  still fails after 30 s. The error names the position, the time waited and whether an older
  transaction held it back. A transaction that only reads holds no feed back
  (`story:feed-wait-under-load`).

## [0.32.0] - 2026-11-29

### Added

- A request record (`GET /__spindle/requests`, `run --observe`) marks a bound command whose store
  could not say whether its commit landed (a PostgreSQL commit whose deadline fired after COMMIT
  was sent) with `"committed": "unknown"` beside `kind: "store"` in its `refused_bound` entry, as
  the dead-letter listing marks its dead letter where one is kept: that command may have been
  written, and its events are listed in `GET /api/events` where its commit landed. Every other
  entry has no `committed` key, the format stays `spindle-requests/1`, and `spindle_bound_refusals_total` still
  counts it as `refusal="store"` (`story:refused-bound-marks-an-unknown-commit`).
- With `--observe`, `GET /__spindle/metrics/families` answers a `spindle.observe.MetricFamilies`:
  every family `GET /__spindle/metrics` exposes, with its kind, labels, level, unit and summary,
  in the exposition's order, the same in both series modes; the query is ignored and any other
  method answers `405` with `Allow: GET`. A reader builds its queries from it instead of from a
  list of its own. Without `--observe` it answers `404`, like every reserved route
  (`story:metric-families-route`).

## [0.31.0] - 2026-11-29

### Added

- `toolchain install [VERSION]`, `toolchain list` and `toolchain which [VERSION]` install, list
  and name a released `b10x-spindle`, so a project that runs `conform --suite` in CI pins its
  version with one command instead of an install script. The version is the one given, else the
  one the nearest `spindle-toolchain.toml` at or above the working directory pins
  (`format = "spindle-toolchain/1"`, `version = "X.Y.Z"`). `install` fetches the archive for the
  host's target from the release page, or from `SPINDLE_TOOLCHAIN_BASE_URL` (`https://`, `file://`
  or a directory; plain `http://` is refused), checks it against the release's `SHA256SUMS`
  always and, for a release that signs (0.29.0 and later), verifies the archive and `SHA256SUMS`
  with the external `cosign verify-blob` against the release workflow's identity, and caches the
  binary at `X.Y.Z/b10x-spindle` under `SPINDLE_TOOLCHAIN_DIR`, `$XDG_CACHE_HOME/b10x-spindle/toolchains`
  or `$HOME/.cache/b10x-spindle/toolchains`. A mismatch, a missing or failing bundle, or no
  `cosign` on `PATH` exits 1 and caches nothing; a release before 0.29.0 without a signature is
  cached, named and exits 2, and `list` and `which` mark it unsigned (`story:toolchain-install`).

### Fixed

- A leader paused between the last statement of a write and its `COMMIT`, whose database session
  the server ended meanwhile (the store's `idle_in_transaction_session_timeout`, or
  `pg_terminate_backend`) while another process took its lease, now answers that command `503`
  and exits 1, as for a pause anywhere else in the write, instead of `500` with
  `"committed": "unknown"`. A write under a lease whose commit outcome is unknown is sent again
  once with the same idempotency key: it is answered as landed where the first attempt
  committed, refused by the lease's fence where another process holds the lease, and lands once
  where the lease is still held; any other answer stays unknown. Writes without a lease are
  unchanged.

## [0.30.0] - 2026-11-28

### Added

- `play --component` takes the bound within which its peers must listen and link as
  `--link-within <SECONDS>`, read from the setting `link_within` (`SPINDLE_SETTING_LINK_WITHIN`)
  where the flag is not given: whole seconds, at least 1, 30 by default, so every timing is as
  before. One bound covers both reaching the peers and their links, as `play --help` now says
  instead of "up to 30 s" twice (`story:link-bound-setting`).
- `spindle.observe` specifies the label vocabulary of the metric families, `MetricLabel`
  (`domain`, `component`, `kind`, `name`) with `MetricLabelKind` (`entity`, `command`, `view`,
  `event`, `external`, `binding`, `console`), and its rule: no label value is an entity
  identity, an actor, a path value or anything else the model does not declare, so a family
  whose labels all come from the vocabulary has its cardinality bounded by the model; a series
  whose `kind` is `console` carries no `name`, and the series of a request to the console hold
  values Spindle defines in `route`, the console's own path, and `operation`, `<METHOD> <path>`.
  The 18 existing families keep their own labels, some with values Spindle defines, not the
  model: `carried`, `class`, `counted`, `failure`, `method`, `mode`, `refusal`, `retried`,
  `source`, `status_class` and `timed`.
  `MetricFamily` gains two required fields, `level` (`MetricLevel`: where in the run the family
  measures) and `unit` (`MetricUnit`, `none` for a family that counts things the other units do
  not name); `ess/fixtures/observe/metrics/families.json` gives both for each of the 18 families.
  The exposition does not change: every family keeps its name, type and labels
  (`story:observe-label-vocabulary`).

### Changed

- `spindle-kernel` pins `eventlog-core`, `eventlog-postgres` and `eventlog-sqlite` to eventlog's
  commit `c3a8db5d70470be0cd5a6585c64838ce2d469c0c` (branch `maint/0.10`: 0.10.0 and one change)
  instead of the tag `0.10.0`, until eventlog 0.10.1 is tagged. A local PostgreSQL open of a
  current schema now issues no DDL: no `eventlog_expected_*` temporary tables and no catalog
  comparison, where the PostgreSQL lane spent most of its statement time in that per-open shape
  check. A hosted open and `store migrate` still check the shape. Locally, on 4 CPUs of a busy
  host, three runs each, alternating: the lane's parallel part took 80.4, 69.8 and 83.2 s before
  and 62.4, 59.1 and 60.1 s after, of its 100 s bound; its slowest test 14.4 s before and 12.6 s
  after (story:postgres-lane-margin-ci).

### Fixed

- A bound command or a seed entry whose PostgreSQL commit has an unknown outcome is no longer
  sent again as if it had not run. A bound command under `on_failure: retry` stops after that
  attempt, counts no exhausted retry, and is kept as a dead letter marked unknown, which
  `GET /api/dead-letters` lists with `"committed": "unknown"`; a replay that meets an unknown
  outcome answers `200` with `"result": "unknown"` and the id of its new, marked dead letter. A
  binding that escalates still escalates. A seed entry whose outcome is unknown is logged at
  error level as one that may have been written, counted `rejected`, and ends the seed failed
  (exit 1), but `seed.json` or a leased run's record keeps it done with its request id
  remembered, so a restart does not send it again. A served run prints such a bound command as
  one that may have run, not one that did not run. `spindle_host::Failed::unknown` and
  `spindle_kernel::DeadLetter::unknown` carry the mark; every other store error retries and is
  rejected as before (`story:unknown-commit-in-seed-and-retries`).

## [0.29.0] - 2026-11-28

### Added

- Each release asset (every archive, the SBOM, `IMAGES` and `SHA256SUMS`) carries a cosign keyless
  signature, uploaded beside it as `<asset>.sigstore.json`, and a SLSA build provenance
  attestation in the repository's attestations; the image's manifest list is signed by its digest
  and attested the same way. The signer is `release.yml` at the tag's ref, or at
  `refs/heads/main` for a backfill, which fails before it builds anything when it is dispatched
  from another ref. A new job `sign`, the only one with `attestations: write`,
  and `image-manifest` are the only jobs with `id-token: write`, and neither runs on a pull
  request; cosign v3.1.6 is checked against its pinned sha256 before it runs, and
  `actions/attest-build-provenance` v4.2.2 is pinned by commit. `publish` uploads each bundle with
  its asset, then downloads every asset back from the page and verifies it with
  `cosign verify-blob` and `gh attestation verify`, the image with `cosign verify` and
  `gh attestation verify oci://`, and fails the run on any check that fails. `gh` must answer one
  JSON list, every attestation in it must be signed by `release.yml` at `refs/heads/main` or at
  the tag's ref, each at the tag's ref must name the tagged commit, and one must name the commit
  of the run, so a backfill passes beside the attestations of the tag run and of earlier
  backfills. The README tells a
  consumer how to verify each (`story:release-artifacts-signed`).

### Fixed

- A `POST /api/reset` whose PostgreSQL store did not answer within its deadline, as behind a lock
  another database session holds, keeps the component's store, so the next command runs as
  before. While the reset has changed no row, it answers `503` `{"refused", "committed": false}`
  and nothing was reset; once it has changed rows (a row removed, an earlier store emptied, a
  world row written), it answers `500`, saying that the store is kept and that the reset can be
  sent again. Before, every such reset answered `500` and replaced the store with a lost one, and
  every later command answered `501` until the run restarted; a reset whose world's rows were
  checked against a busy store, before any store was emptied, answered `400` as if the world were
  wrong, and now answers that `503`. `Host::reset` returns
  `HostError::Store(StoreError::Busy(..))` naming the component and the step that was busy; a
  store that fails in any other way is lost as before (`HostError::Reset`, `restored: false`)
  (`story:reset-on-a-busy-store-keeps-the-store`).
- A command whose PostgreSQL commit has an unknown outcome, because the store's deadline fired
  after COMMIT was sent, answers `500` `{"refused", "committed": "unknown"}` where it answered
  `501` with `committed: false`: the write may have landed, so a caller reads before it sends the
  same request again. The request log records it `failed`, and a leased run that finds its lease
  lost does not replace it with its `503`. eventlog's `UnknownCommit` reaches the ingress as the
  new `spindle_kernel::StoreError::Unknown`, displayed `store: …` as before, answered by the new
  `spindle_ingress::Answer::unknown`. A reset whose removal or forgetting of events meets it loses
  the store, as before; one whose world row meets it keeps the store and answers `500`
  `{"refused", "committed": "unknown"}`. A removal or a world row that meets it now counts as a changed
  row (`spindle_host::Host::reset_changed_rows` reads `true`), since it may have landed, so a caller
  does not put back what it removed for the reset.
  Only the PostgreSQL store returns it; a store failure before COMMIT answers `503` or `501` as
  before (`story:unknown-commit-answered-as-unknown`).

## [0.28.0] - 2026-11-28

### Added

- A served `run` bounds its listener: `--max-connections` (512) connections at once, one over it
  waiting in the kernel's backlog until one closes; `--max-head-bytes` (65536) bytes of a
  request's head, and 100 headers, a larger head answered `431` and its connection closed before
  anything is handed on or recorded; a connection closed that sends no head for 10 s (an idle
  keep-alive one included) or whose answer makes no write progress for 10 s, as to a client that
  never reads, over TLS as over plain TCP; a body that pauses for longer than 10 s, or takes over
  10 s in all, refused `408`; and
  `--request-timeout` (30) seconds per request from the end of its body read, a request no thread
  took by then answered `503` with `"committed": false` and never run, its client still waiting
  or gone, one taken `504`, its command still completing. When the listener closes, each
  connection still waiting in the socket's backlog, at the cap or not yet accepted, is taken and
  its one request answered as during the drain (outside `/__spindle/` `503` once the run stops
  taking work, the probes there as always) rather than reset; none after them is accepted. `spindle_ingress` gains `Limits` and
  `Surface::limited`. The proxy secret, the guarded listener's token and `spindle-control`'s token
  are compared in time that depends only on their own length, where a presented value of another
  length returned at once (`story:listener-limits`).
- `run` under a specification with another digest than a durable store recorded judges every
  stored row under each invariant the new specification declares on the row's entity, as a row at
  rest is judged, and exits 3 before listening or reading stdin, printing one line per broken
  invariant with the entity, the statement and how many stored rows break it
  (`spindle_kernel::Misfit::Invariant`); a row the invariant leaves unknown fits. Every misfit
  line, of any kind, prints each name, state and statement escaped so that it stays one line: a
  backslash as `\\`, a line feed and a carriage return as `\n` and `\r`, any other control
  character and U+2028 and U+2029 as `\u{..}`, a tab as it is. Before, only
  the rows' fields and states were compared, so a run started over rows its specification does
  not admit. The record is unchanged, so a row that already broke an unchanged invariant now
  refuses the next start under another digest. On SQLite and PostgreSQL alike
  (`story:entity-invariant-over-stored-rows`).

### Fixed

- A command whose PostgreSQL store did not answer within its deadline answers `503`
  `{"refused", "committed": false}`, safe to send again, where it answered `501`, the status of a
  command the runtime cannot complete; the request log records it `failed`, not `not-served`.
  eventlog's `Deadline`, which it returns only before a commit begins, reaches the ingress as the
  new `spindle_kernel::StoreError::Busy`, displayed `store: …` as before. Only the PostgreSQL store
  returns it: eventlog-sqlite 0.10.0 never returns `Deadline` (a busy SQLite database is its
  `Backend` error), so a command whose SQLite write is busy still answers `501`. The case seen: a
  command to a new leader while the former leader, paused, still held a database session answered
  `501` "event store deadline exceeded during database statement or lock"; the likely cause, read
  and not proven, is the component's publication lock, which eventlog's feed read holds exclusive
  until its transaction ends and every write waits for. Such a command now answers `503` until the
  paused leader's session ends at the store's idle timeout, at most 10 s; the window is answered,
  not closed. Reads held so are unchanged: outside a drain, a view answers `501` `{"refused"}`,
  and `GET /api/events` and `GET /api/history` answer `500` `{"refused"}`; during a drain after
  SIGINT or SIGTERM an events or history read still waiting for the store is cut off and answered
  `503`, as before. A `POST /api/reset` held so answers `500` and leaves the component's store
  lost until the run restarts, as before (`story:reset-on-a-busy-store-keeps-the-store`)
  (`story:new-leader-write-while-old-paused`).
- A leased `run` on PostgreSQL finds its seed record also when a later release removed the
  component whose lease table held it: a part-done seed resumes after its count, and another seed
  file exits 1 naming both digests. Before, the record was read only from the current components'
  tables, so the store's rows with no record read as seeded and a complete record was written
  over it. Where no current component's lease table holds a record, the start lists the schema's
  lease tables of no current component by table name, with one `pg_tables` query, and reads those
  that hold a `lease` row (`spindle_kernel::Lease::orphan_tables`, `orphan_seed_record`); records
  alike are one, records that differ exit 1 naming the tables, and a record in a current table
  wins. The next write moves the record to the first component's table in one statement under
  that table's lease and the old table's own, which the run takes for it and releases after
  (`take_orphan`, `gather_orphan_seed`, `release_orphan`); while another process holds the old
  table's lease the record is read and not moved, and a line says so. A reset by a leased run
  without a seed removes the record from those tables too, before it empties any store: it
  refuses a body that is not a world, or a world clock it cannot take, before it touches a record;
  then it takes every such table's lease, which it keeps until it answers (`renew_orphan`), and
  removes every record in one transaction (`forget_orphan_seeds`). While another process holds
  one lease the reset is refused `409` naming the table and no record is touched; where a record
  cannot be removed it is refused `500` naming the table and none is removed. Either changes
  nothing, since a store emptied with the old record left would read as seeded at the next start.
  A reset that then changes no store's rows (`spindle_host::Host::reset_changed_rows`) puts the
  records back in one transaction before it answers (`record_orphan_seeds`), whatever it answers:
  `400` for a row of its world, `503` where the lease's fence refused its first write, `500` where
  a store refused its first removal; a run that lost its lease puts them back before it exits,
  renewing the leases of those tables, not its own, until the reset asks, at most two store
  operations (`spindle_kernel::postgres_store_wait`) and the run's wait for its lease thread. The
  answer stands, and where the put-back fails it also names the tables whose record was lost, at
  least `500`; a reset whose claim took no lease, as on a schema with no removed component, keeps
  its answer as it is. The run waits for the claim and the put-back a statement's timeout for each of
  their statements, so a slow put-back is not answered as lost; a claim it stopped waiting for is
  undone behind it: no lease is kept and no record is lost. A removal from a current table that
  fails after the reset is printed naming that table.
  One schema holds one leased deployment (`story:seed-record-after-a-component-is-removed`).

## [0.27.0] - 2026-11-28

### Added

- `conform`, `run --scenario` and `spindle_conformance::HostTarget` run a scenario that awaits a
  step its system takes itself, a command every grant of which is a `system: true` actor (ess/27):
  the await issues the command into the scenario's host as that actor, the first by name, with the
  inputs its system decides chosen in the order of ESS's interpreter (the instance, a stated
  value, then absent for an `Optional`, the held rows a `when_related:` guard reads, or one minted
  value), and answers the first that takes an accepting branch, or the forced external one; with
  none, nothing is issued, held for the declared bound. Every such scenario was skipped before.
  An await is not counted among a replay's commands, and its act's line names no outcome.
  `spindle_host` gains `Host::identities` (`story:conform-awaits-system-steps`).
- `task check:postgres` without `SPINDLE_TEST_DATABASE_URL` starts its own throwaway PostgreSQL
  cluster under `target/` with CI's server options (TLS from a CA it issues, which it exports as
  `SPINDLE_TEST_DATABASE_CA`, `max_locks_per_transaction=256`, `max_connections=300`), runs the
  lane against it and removes it, on success, failure and SIGINT alike; the task fails when the
  directory or the postmaster is left. `initdb` and `pg_ctl` of PostgreSQL 13 or later come from
  `SPINDLE_PG_BIN` or `PATH`, and a major other than 17 is printed with a warning; the cluster
  takes CI's `en_US.UTF-8` locale where the host has it, else `C.UTF-8` with a warning. With
  `SPINDLE_TEST_DATABASE_URL` set it starts nothing, as before. `scripts/postgres-lane.sh` holds
  the options, CI's `docker run` passes its image exactly those, and `task check` refuses any
  other server option CI's PostgreSQL job could set (`story:postgres-lane-runs-locally`).

### Fixed

- A leading `run` on PostgreSQL exits within `--drain` (counted only while requests wait), the
  longest `timeout_ms` of an `[egress]` call and 5 s of SIGINT or SIGTERM, also while another
  session on the server holds a transaction open, and `run --help` names that bound. The wait
  that held the exit was the egress lane's read of the feed: once the run had saved a cursor
  after the older transaction began, the read waited in `LogStore::published` for the feed to
  answer that write, up to `PUBLISH_WAIT` (30 s) or until the transaction ended, and the run
  joined the lane before it released its leases: in the case that measures it the leader exited
  8.0 s after the signal, and at most 0.15 s now (20 runs). The read is given up once the lane
  is stopped (`spindle_kernel::Reading::events_placed_after_unless_stopped`, whose wait for a
  turn stops too), the cursors are still saved before the leases are released, and each release
  at exit waits at most 1 s for its statement and the lease row's lock, where it waited a third
  of `database_lease`. The same wait held the exit through a `GET /api/events` or
  `GET /api/history` under way beside the run's thread, which the listener's close waited for:
  such a read cut off by the signal while it waits for the store, for its feed or its turn,
  answers `503` `{"refused": "the run is stopping"}`, as every request that arrives after the
  signal is; a read that completes answers normally, with its events, even after the signal
  (`spindle_host::Reader::stopped_by`, `HostError::ReadStopped`, and the reading handle's
  `events_after_unless_stopped` and `events_head_unless_stopped`, which return `None` only for a
  read they gave up) (`story:leader-exits-promptly-on-sigterm`).
- A `run` on PostgreSQL given `database_lease` and a seed decides the seed from a record of its
  progress in the store, whatever lease token it took, as a `--state` run decides it from
  `seed.json`. Before, the seed ran only while every lease was at its first token, so a restart of
  the only process, a changed seed file and a first process that took its leases and exited before
  seeding (exit 3 on a misfit) never seeded again. The record is the row `seed` of the first
  component's `<prefix>_p_lease` table, `{"digest", "done", "rejected"}`, which `store migrate`
  already creates: written by the lease thread on the lease connection only while the lease row
  names the run's token and session (`spindle_kernel::Lease::seed_record`, `record_seed`,
  `forget_seed`), so no connection is added. A start looks for it in every component's lease
  table, so a record kept before a component that sorts first was added is found, and the next
  write moves it to the first one's in one statement under both leases (`Lease::move_seed`); a
  records alike in several tables, as a rollback across a release that changed the components
  leaves them, are used as one and gathered into the first one's table (`Lease::gather_seed`),
  while records that differ exit 1 naming the tables. With no record and no row the whole seed is
  sent; with the same file part done the rest is sent, rejected entries first; once done, one line
  names the store and nothing is sent; another file exits 1 before the run serves a request, naming both
  digests, unless the store holds no row. A store with rows and no record (seeded by 0.26.0, or
  filled by `state move`) is taken as seeded: one line, nothing sent, and a complete record
  written. Resets write the record as they do `seed.json`, and one by a leased run without a seed
  removes it. Without `database_lease` nothing is recorded, as before (`story:seed-under-a-lease`).

## [0.26.0] - 2026-11-28

### Added

- A served `run` given `--tls-cert <FILE>` and `--tls-key <FILE>` serves HTTPS on its listener,
  TLS 1.2 and 1.3 on `ring`; with `--tls-client-ca <FILE>` every client, the proxy in front, must
  present a certificate that CA signed (mTLS), on every route, `/__spindle/live` and
  `/__spindle/ready` included. A file that cannot be read, holds no certificate or key, or a key
  that does not match the certificate exits 2 before listening, naming the flag and the file. The
  listening line is unchanged, and a renewed certificate is read by a restart
  (`story:listener-tls`).
- `run` on a durable store an earlier specification wrote starts only where every stored row stays
  readable, and otherwise exits 3 before listening or reading stdin, naming on stdout each entity
  and field (or state) the new specification cannot read: a field removed while rows hold a value
  of it, a field retyped so that a stored value no longer reads (compared by structure, then each
  stored value read under the new type as a command's value is admitted: an enum value added, a
  struct member added as optional, or a newtype prefix, alphabet or invariant every value meets
  fits), a non-optional field added, or made required, that rows lack, a state removed while rows
  rest in it, or an entity removed, or moved to another component's store (named), while it holds
  rows.
  Each PostgreSQL store, each served component's SQLite file and the SQLite file of `run` reading
  stdin records the model's digest and its entities' shapes, as one event of the stream
  `spindle:log`/`specification` that `GET /api/events` never answers; every store is checked
  before any records. A store with rows and no record records the specification unchecked, with
  one line saying so. No migration is offered. `spindle_kernel` gains `Shapes`, `Model`, `Fit`,
  `Misfit` and `LogStore::{recorded, check, record, fit}`; `spindle_host` gains `HostError::Misfit` and
  `Host::unrecorded` (`story:spec-change-over-stored-rows`).
- An environment's `[egress]` table binds a published event to an `[http.<name>]` call
  (`"<qualified event>" = "<name>"`, method `POST`), and a served `run` posts each such event
  there: one `spindle-egress/1` JSON body per event (`format`, `event`, `component`, `log`,
  `position`, `fields`; `log` is the store's event log id, a new one once a reset recreated the
  file, so `component`, `log` and `position` name one event), at least once, in commit order
  per component store, beside the thread that runs commands. A failed or non-`2xx` post is sent
  again after a pause that doubles up to 5 s, the component's later events waiting for it. The position up to which the call answered `2xx` is
  kept in a reserved `spindle:log` stream of the component's own log, SQLite or PostgreSQL, which
  `GET /api/events` and `Store::events_after` do not list, and a restart posts the events after
  it. An egress naming an event no component publishes, or one of a component kept in `memory`,
  exits 3 before listening; a call named only by an egress is no longer refused as unused.
  `spindle_capability::Environment` gains `egress` and `egress_of`, `spindle_kernel::Store` gains
  `egress_position` and `egress_posted`, and `spindle_kernel::Reading` gains
  `events_placed_after`, each event with its own store position, which an egress posts; the
  host's reading handle answers it as the store does (`story:event-egress-webhook`).
- A command a binding or a tick invoked whose last attempt was refused or did not run, and that
  its binding did not escalate, is kept as a dead letter in the store of the component that
  accepts it, where a served run printed it on stderr as `dropped` (a refused one not at all) and
  lost it. `GET /api/dead-letters` lists each with its id, component, binding, event, command,
  outcome, error and attempts, never a value of its input (`spindle.observe.DeadLetters`), and
  `POST /api/dead-letters/replay` with `{"component", "id"}` runs it once more, without the
  binding's retries, a refused or failed replay kept as a new dead letter
  (`spindle.console.ReplayAnswer`); both are console routes, off with `--console off`. A dead
  letter survives a restart on SQLite and PostgreSQL, is no event of `GET /api/events`, is
  replayed at most once, and is forgotten by a reset, whose empty stores never give its id
  again. stderr says `kept as dead letter <id>` where it said `dropped`, and `dropped` with the
  store's reason where the store could not keep it. `spindle_kernel::Store` gains
  `keep_dead_letter`, `dead_letters`, `take_dead_letter`, `last_dead_letter_id` and
  `continue_dead_letter_ids`; `spindle_host::Failed` and `RefusedCommand` gain `dead_letter` and
  `not_kept`, `Host::dead_letters`, `Host::replay` and `Host::replayed` list and replay them,
  and `Host::take_unkept` hands a served run each refused command its store could not keep
  (`story:dead-letters-kept-and-replayed`).
- A served `run` given `--caller-token <FILE>` verifies each request's caller itself from its
  signed token, `Authorization: Bearer <JWT>`: the signature against the issuer's key set (JWKS,
  `https://`, or `http://` on loopback), the issuer, the audience and the expiry, its claims
  mapped by the TOML file to an actor and its attributes. A request without a valid token answers
  `401` before anything of it is read and is neither recorded nor counted; one whose claims map to
  no caller of the model answers `403` "not granted" and writes nothing. The key set is fetched
  before listening (exit 1 when it cannot be) and again every `refresh_seconds`, so a rotated key
  verifies without a restart, and a key removed from the set stops verifying. Only
  `/__spindle/live`, `ready` and `seed` answer without a token; the other routes under
  `/__spindle/` need a token whose claims map to a caller of the model. The console routes are
  off (`--console on` exits 2), and a mapping naming an actor or attribute the specification does
  not declare, or leaving a required attribute of a mapped actor unmapped, exits 1.
  Given with `--trusted-caller-header` or `--fixed-actor` the run exits 1; off loopback it requires
  `--tls-cert` and `--tls-key`, and exits 2 without them (`story:verified-caller-token`).
- Each release publishes the image `ghcr.io/beyond10x/spindle:<version>`, one manifest list for
  `linux/amd64` and `linux/arm64`: the release's gnu binary on `gcr.io/distroless/cc-debian12`
  pinned by digest, run as UID 65532 with `b10x-spindle` as the entrypoint, from the new
  `Containerfile`. On a runner of each architecture the release workflow refuses the image unless
  it answers the release's `--version`, runs as a numeric user other than root, and answers a
  request sent with the trusted caller secret from outside the container to a `run` on `0.0.0.0`,
  before a job of its own pushes that same image by digest; a version tag already in `ghcr.io` is
  left as it is where it lists the two checked images and refused, never moved, otherwise. The
  release's `IMAGES` asset, listed in `SHA256SUMS`, names the manifest list by digest, and the job
  summary prints it. A pull request that changes the workflow builds and checks both images and
  pushes nothing; a backfilled tag cut before the image existed publishes its assets without
  `IMAGES` (`story:spindle-image-published`).

- Several served `run` processes of one specification given the new setting `database_lease`
  (whole seconds) may start on one PostgreSQL store. Each component's tables hold a lease, a row of
  `spindle_<component>_p_lease` that `store migrate` creates; the process that takes every lease,
  in component name order, leads and is the one writer, renewing them every fifth of
  `database_lease`. Leases apply only where `database_lease` is set: without it a run takes no
  lease and behaves as before, so two processes on one store both write, and replicas must set it.
  The lease takes one connection of the serving role beyond components x `database_pool`, so the
  role's `CONNECTION LIMIT` must leave room for it. The others stand by: they print the listening
  line, answer `/__spindle/live` `200`, `/__spindle/ready` `503` with `"standby": true` and every
  other request `503`, open no store, write nothing, post no event to a webhook and keep no dead
  letter. A standby takes over once the leader's lease ends or its database session does, as a
  killed leader's does (measured 0.7 s after a SIGKILL), and skips the seed, which runs only under
  the leases' first token. Every write checks its lease's token in its own transaction, so a leader
  paused past its lease lands nothing once it resumes, answers the requests it took `503`, and
  exits 1 naming the lease; so does a leader whose write the check refused, or whose lease session
  ended, as a renewal lands only on the session that took the lease. A leader whose lease is not
  known still held posts no event; the process that takes over posts from the last position the old
  leader saved, so a failover may post an event again, with the same `component`, `log` and
  `position`, for a consumer to de-duplicate on. A standby whose lease connection is closed or
  refused stands by on, connects again, and warns naming the leases and the connection error. A
  leader paused inside a write holds its lease row until the store's 10 s idle timeout ends its
  transaction, so the takeover comes at most one lease plus 10 s and one ask of the standby after
  the pause; a session outside Spindle that locks a lease row stops the takeover while it holds it,
  and the leader exits 1 after one lease without a renewal. A write that failed committing nothing,
  where the lease is then found lost, answers `503`. A `database_lease` that is not a whole number
  from 1 to 86400 exits 1 before connecting, and with it tables a release before leases migrated
  are refused until `store migrate` runs again (`story:several-writers-one-postgres`).

## [0.25.0] - 2026-11-27

### Added

- A served `run --clock` steps its clock: `POST /api/clock` `{"at": "<RFC 3339>"}` moves it
  forward to that instant between commands and answers `{"at"}`, `GET /api/clock` answers where
  it stands, and a reset world may carry `"clock"` to move it there. The clock holds an instant to
  the millisecond: every instant that sets it (`--clock`, a stdin line's `"at"`, the route, a reset
  world's `"clock"`) is floored to the millisecond, so a step to the instant the run answered moves
  nothing. An instant before 1970-01-01T00:00:00Z is refused: `--clock` exits 2 naming the flag
  and the instant, and the route and a reset answer `400` and move nothing. An instant before the
  clock's is refused (`409` on the route, `400` on a reset, which then empties nothing); without
  `--clock`, and on an embedded or Node host, both methods and a reset world carrying `clock`
  answer `409`. Every record of `GET /api/events` carries `at`, the time its command ran, as
  `GET /api/history` does. The route takes the proxy secret as every `/api/*` route does, and a
  specification route at `/api/clock` is refused at start. `spindle_host::Published` gains `at`,
  `spindle_host::World` gains `clock`, `spindle_ingress::Console` gains `Clock` and `Step`
  (`story:served-clock-steps`).
- `run --stdin` reads JSON lines on stdin where a component is `reached_by: network`, instead of
  serving HTTP: every component runs in the one process on one store and the event bindings fire
  as on any other stdin run. Given with a flag only a served run reads (`--http`, `--port`,
  `--address`, `--fixed-actor`, `--fixed-caller`, `--trusted-caller-header`,
  `--trusted-caller-secret`, `--observe`, `--observe-requests`, `--observe-series`, `--seed`,
  `--drain`, `--log-format json`), it exits 2 before anything is loaded. The rally page's "Drive it
  by hand" now runs as written, where its command served HTTP and never read its lines; its output
  shows the `ObserveBall` commands each `BallMoved` invokes (`story:rally-example-reads-stdin`).
- A view filter that quantifies over a list member of an outer list field's element
  (`exists g in slots: (exists w in g.words: w == "x")`) is answered with the rows ESS's
  interpreter answers, each inner element read at the outer element's path
  (`slots.<n>.words.<m>`). Before, the host refused the view whole as `unsupported`
  (`story:view-filter-nested-element-quantifier`).
- A test pins that a `when_related:` guard whose `via:` names a member of a struct input
  (`via: input.<struct>.<member>`) is refused when the specification loads, with ESS's
  `[undeclared_reference]` naming the guard, so no such guard reaches the kernel, whose read of the
  row's identity is the top-level input field ESS reads. The day ESS accepts the guard the test
  fails and the kernel's read follows the path (`nested_related_via_is_rejected_at_load`,
  `story:related-via-nested-input`).

### Changed

- The kernel runs an outcome whose `affects:` entry walks an input list
  (`each: {in: input.<list>, as: <name>}`), as ESS's interpreter does: for each element, in list
  order, the entry acts on the row the element names. With `sets:` it updates that row if held and
  creates it in the entity's `initial` state if not; a `moves:` or `deletes:` entry acts only on a
  held row. An element the entry's `where:` does not select is skipped, an element naming the
  subject is skipped, `repeated: last_wins` keeps the last element naming a row, and a `Decimal`
  identity written `1.0` names the row held as `1`. `admit`, `run` on stdin and the HTTP ingress
  answer such a command, where the kernel refused the outcome as `unsupported` before it ran
  (`story:affects-over-input-list`).

### Fixed

- `conform`, `run --scenario` and `spindle_conformance::HostTarget` answer an `Optional` view
  field the row never wrote as ESS's interpreter does: `null`, unless the field carries
  `presence: omitted_when_absent`, and `null` for a field read through a reference that names no
  row, where the field was left out unless it carried `null_when_absent`, so a scenario's view
  check disagreed with ESS on the same state. A served view still leaves such a field out, as
  ESS's published contract declares it optional and not nullable
  (`story:view-rows-absent-optional-fields`).
- `play --component` no longer links a peer to itself: a connect to a peer's port that nothing
  listens on yet can leave from that same port and reach itself, and the process then failed on
  its own `hello`. `spindle_host::Host::connect` refuses such a connection, naming the address,
  and closes it with a reset, so the peer can listen on that port at once; the caller tries again
  until the peer listens. The new `Host::link` makes an open connection the link to a peer, with
  the same refusal (`story:peer-connect-test-steady`).
- The kernel asks a decider for an external cause only where its answer changes the outcome. A
  request ESS's interpreter answers the same under every forcing (a present-related refusal or the
  wrong state, read after an external branch declared before the held-state check) is answered
  with no decision on hand; before, a decider with no answer turned it into an error.
  `DecideAdmission` answers `not-provided` for a refusing decision that binds an implementation
  the environment does not provide, where it errored on a host decider with no answer for
  `refused` (`story:look-ahead-asks-only-where-it-matters`).
- A view filter that quantifies over a `Map` field of the row with `exists` or `forall`
  (`exists v in stamps: v > "2026-01-01T09:00:00Z"`) is answered with the rows ESS's interpreter
  answers, where the host refused the view whole as `unsupported`. The values are walked in key
  order and each is typed by the map's value type, so a `Timestamp` value, or a newtype over one,
  is ordered by the instant it names, not by its text: `2026-01-01T10:00:00+02:00` is before
  `09:00Z`. A quantifier over a `Map` parameter stays refused
  (`story:view-filter-map-value-order`).
- A command that creates an instance under an identity it was supplied and an instance already
  holds, established by a scenario or created by an earlier command, is answered in `conform`, `run
  --scenario` and `spindle_conformance::HostTarget` as ESS's interpreter answers it: unavailable,
  a request no branch of the model describes, in ESS's words, where it was answered as reaching no
  declared outcome. `run --scenario` prints `, unavailable` on such an act's line. In `conform`
  and `run --scenario` a scenario whose create meets a held identity now ends `error`, as ESS's
  runner counts an unavailable answer a `target_failure`, so a known-failures file that names such
  a scenario no longer lets `spindle_conformance::Run::passed_with` pass.
  `spindle_kernel::ExecuteError::Undeclared` gains the public field `held`, the creating outcome
  and the entity (`spindle_kernel::HeldIdentity`), which breaks code that builds that variant or
  destructures it without `..`; its kind and message do not change
  (`story:create-on-held-identity-unavailable`).
- A command names a `Decimal` or `Binary64` identity whatever its spelling: one sent as `1` finds
  the row created as `1.0`, and the reverse, as ESS 0.99.2's interpreter reads both as one value,
  where it answered that no row has the identity, or created a second row. The kernel keys every
  identity a command reads or writes by in one spelling, whatever its declared type: an integral
  number within 64 bits as the integer (`1.0`, `1e0` and `-0.0` as `1`, `1` and `0`), any other as
  the binary64 it reads. A reset's world row and a row `Host::establish` writes are keyed the same
  way (`spindle_kernel::one_spelling`), and so are the host's reads by identity: a view read by
  identity (`Host::view`), a view field or filter read through a reference, and an instance's
  history (`Host::history`, `GET /api/history?identity=`) find the row by either spelling. A
  refusal for an identity no row has names it as the caller sent it. The identity a store scans reads `1`; a `Decimal` field keeps its spelling in
  the row and the event payload. A durable row created with a `Decimal` or `Binary64` identity
  spelled `1.0` or `1e0` before this change is keyed so and is no longer found; it is not
  migrated (`story:decimal-identity-any-spelling`).
- A command's `unknown_instance:` refusal whose error has a required field the outcome gives no
  source is not served, as ESS's served application does not serve it: a request that selects it
  answers `501` naming the outcome and the field, nothing is written, and `admit` and `run` list
  the outcome as answered `501`; the command's other outcomes run. It answered the refusal
  without that field, a body the published schema refuses. An `Optional` such field is still left
  out (`story:unknown-instance-unsourced-unserved`).
- A value the runtime mints for a declared error's field, `{generated: true}` or one its outcome
  gives no source, no longer takes a draw from the sequence identities and other generated values
  are minted from, as ESS's interpreter draws no tick for it: under a mint that answers ESS's
  ticks, every value minted after such a refusal is the one ESS mints, where it ran one tick
  ahead. `spindle_kernel::Mint` gains `error_uuid`, by default a random version 4 UUID; a seeded
  mint (`run --mint-seed`, `Host::seeded`) answers it from a second sequence of its seed, so a
  refusal no longer moves the identities minted after it (`story:error-payload-generated-fields`).
- A `GET /api/events` cursor taken before a restart reads every event the restarted host
  commits, once each, where on a fixed clock (`run --clock <at>` with `--state`) it skipped those
  whose command took a sequence the cursor had passed, without an error; a cursor from
  `published_head` read the events before the restart again. Each mark of a cursor now names the
  log of events its store keeps (`spindle_kernel::Store::events_id` and `Reading::events_id`, `0`
  by default: a memory store draws one at random when it is made, a SQLite or PostgreSQL store
  reads it from the first event of its log, so nothing is written for it and a file of any
  release has one; the wasm worker's store keeps the default). A cursor from another run reads
  each store of the log it marks after the position it marks, as the history cursor does, so a
  store that kept its writes goes on from them; a store of another log (a new memory store, a
  SQLite file a reset created again) is read from its start; the rest of a write the cursor
  answered in part is read once first. A cursor of an earlier release names no log and is read
  as before: every store from its start, the events up to its last skipped by their commands'
  sequences, so on a fixed clock it still skips the restarted host's first events. A cursor taken
  before `state move` names the SQLite file's log, which the PostgreSQL copy does not keep, and
  reads the moved events again. At the end, a cursor taken before a restart answers a cursor of
  the new run at the same place, where the CLI reference said the same cursor. A cursor from the
  same run reads as before (`story:events-cursor-across-restart`).

## [0.24.0] - 2026-11-27

### Added

- An event binding whose `on_failure` escalates runs, where `run` exited 1 before listening or
  reading stdin: universal (`on_failure: {escalate: {emits: <event>}}`) or chosen per refusal
  (`escalate: {emits: <event>, outcomes: [...]}` beside `drop:` and `retry:`). An attempt the
  policy escalates invokes the command no further; the component that ran it publishes the event
  once, its fields taken from the command's input, an optional one the input lacks left out, and
  the bindings that listen for it run. A required field the input lacks publishes nothing and
  reports the escalation unmet. Served (stderr names each escalation, published or unmet, and no
  longer calls an escalated attempt `dropped`), on stdin (the refused command's line carries
  `"escalated": {"event", "payload"}`) and in `conform`, whose scenarios that select an escalated
  refusal now execute. `--drop-retries` keeps every escalation. The event goes to the outbox, is
  not in the event history, and is lost if the process stops before it is delivered. A binding
  that escalates into an event the component running its command does not publish exits 1 at
  start, naming the binding, the event and the component. `spindle_host::uncarried` is removed;
  `spindle_host::Report` gains `escalated` and `invoked` (`story:binding-failure-escalates`).
- `conform`, `run --scenario` and `spindle_conformance::HostTarget` observe the commands an
  event binding invoked: every attempt, a refused or failed one included, with the input the
  binding sent, so a scenario's invocation checks execute where they were unsupported
  (`story:binding-failure-escalates`).
- An outcome whose payload or `sets:` field is filled through a declared conversion
  (`conversions:`) runs in `run` and `conform`, as ESS's interpreter runs it: the value is passed
  on unchanged, and a value read from a row (`{subject: …}`, `{changed: …}`, `{related: …}`) is
  checked against the conversion's source and target type, one the target refuses answered
  `invalid input` (`400` when served) before anything is written, where ESS refuses it as the
  request's. Before, a request that selected such an outcome was refused `unsupported: the
  conversion … into <field>`. A `{response: …}` field through a conversion stays refused by name,
  as ESS does not interpret it (`story:payload-field-through-conversion`).
- A value source that reads a field or the state of a row through another row
  (`{related: {via: [input.<field>, <field>], field: …}}`) runs in `run` and `conform`, as ESS's
  interpreter reads it: the row the input names, then the row its reference names, each as the
  store held it before the outcome. An absent `Optional` reference on the way leaves the value
  absent; a row none carries gives `no_value` and nothing is written; a field read through a
  declared conversion is checked as a one-hop read is; a row of an entity another component owns,
  at any hop, is read only where the owner's store is reached, as for a one-hop read. Before, it
  was refused `unsupported: the value source … of the row … of the row input.<field> names`; a
  chain that starts at a field of the subject stays refused (`story:value-source-through-two-rows`).

### Changed

- ESS moves on to 0.99.2 (the crates, `ess/ess-inputs.yaml`, `ESS_TOOLCHAIN`, and the `ess` CLI
  CI installs and its checksum). Its synthesis fix reaches `conform` without `--suite` and
  `spindle_conformance::synthesize`: for a refusal that quantifies over an input list of a struct,
  the accepting scenario now sends a list of several elements none of which meets the quantifier,
  where it sent only an empty list, and the refusal's `trimmed` witness (the literal between `\v\f`
  and `\r\n`) lands on the element that decides it, where it landed on a filler beside it. Spindle
  passes both, as ESS's interpreter does
  (`the_accepting_scenario_of_an_input_list_quantifier_sends_several_elements_and_passes`,
  `a_trimmed_witness_on_the_deciding_element_is_answered_as_ess_answers_it`). The suite ESS
  synthesises from `ess/` is byte for byte the one 0.99.1 synthesised, and the observe types
  differ only in their header. Its UI change (an overlay reading its opener's params) does not
  reach Spindle, which builds none of ESS's UI crates (`story:ess-pin-0-99-2`).

## [0.23.0] - 2026-11-27

### Added

- `run --log-format json` writes every line a served run prints on stderr as one JSON object:
  `time` (RFC 3339 in UTC), `level` (`info`, `warn`, `error`), `message` (the text line's words)
  and, where the line names them, `component`, `command`, `binding`, `attempts`, `error` and
  `request_id` at the top level, so a log collector reads a dropped bound command or a refused
  seed entry without matching its wording; a line before listening that names an operation not
  served, or an outcome answered `501`, carries it as `command`, or `view` for a view. The error a
  run exits with and a panic are a line too. `text`, the default, writes each line as before.
  `json` on a run that reads stdin exits 1 before reading a line (`story:structured-json-logs`).
- `run --scenario` takes `--decisions`, where clap refused the pair (exit 2): an external cause
  the scenario does not force is answered by the decisions file, and one neither forces nor
  answers does not hold, as before. An act that names an outcome forces it for every cause of its
  command, the file's answers included, until the forcing is consumed or lapses. A decisions file
  the model refuses exits 1 before any step runs; `--answer-default` stays refused with
  `--scenario`. `spindle_conformance::HostTarget::answering` gives a target the same answers
  (`story:replay-with-decisions`).
- An environment document binds external causes to `decisions-file` and names the file in a
  `[decisions]` table (`file`, relative to where `run` starts): `run`, reading stdin or serving
  HTTP, answers those causes from it as it answers from `--decisions`, which wins over the table.
  A cause bound to `decisions-file` with no file named exits 1 before anything runs, naming the
  capability. A `[decisions]` table no `external.` key binds to `decisions-file` is refused when
  the document is read, and `run --scenario`, `play`, `play --component` and `deploy` refuse an
  environment with one (`story:environment-binds-external-decisions`).
- `run --observe-series <per-command|aggregated>` bounds the series `GET /__spindle/metrics`
  writes. `aggregated` writes every label whose value comes from the specification (`route`,
  `operation`, `command`, `outcome`, `event`, `binding`, `entity`, and a bound command's `refusal`
  where it names a declared outcome) empty and sums the series that then share every label: the
  series count does not grow with the number of commands or outcomes, and `component` keeps one
  value per declared component, so a specification of 300 commands writes as many series as one
  of 30;
  `per-command`, the default, writes them as before. Every scrape names the mode in a new family,
  `spindle_metrics_series_mode{mode}`, at 1, also listed in
  `ess/fixtures/observe/metrics/families.json`. The request log and the topology keep every label.
  `--observe-series` without `--observe` exits 2 (`story:metrics-series-bounded`).
- Every event a store commits records what caused its command, read back with it
  (`Store::events_after`, `Origin::cause`, `spindle_kernel::Provenance`): a request's caller,
  its actor, its attributes and the request id the ingress mints for each HTTP request; the
  seed's digest, never its path, with a seed entry's actor, caller and `request_id`; a tick's
  binding; or the binding that ran it with what caused the command whose event it carried,
  recorded as not known in a run split over processes. The memory, SQLite, PostgreSQL and IndexedDB stores keep it, SQLite and PostgreSQL
  in each write's `spindle.written` origin and as the append's actor; an origin written before
  this release reads back with no cause, without a migration. `Host::submit_caused` sends a
  command with its cause (`story:events-record-their-caller`).
- `GET /api/history?entity=<Entity>&identity=<id>` on the console reads the events of one
  instance, oldest first, a page at a time with an opaque `after` cursor and `limit`: each with
  its store position, its civil time, the command and outcome that committed it, its caller and
  cause, its event type and payload. A command's write names every instance it wrote, an
  `affects:` group included, and the events it published are that instance's (`Host::history`,
  `Reader::history`, `Committed::instances`); the request log keeps the cursor and elides the
  entity and identity. A write stored before this release names no instance, so its events are in
  no history; an instance no command changed reads an empty page. The identity is read as the
  entity's identity field is: `identity=42` names the text `"42"` of a `String` identity and the
  number `42` of an `Integer` one, and a quoted `identity=%2242%22` the text. A cursor taken
  before a restart reads on after its store position, whatever sequences the restarted run's
  commands take (`story:entity-event-history`).
- A served `run` answers `GET /__spindle/seed` with the state of its seed, `{"state": "none"}`
  without one, otherwise `running` or `ended` with the entries left and the end line's counts, and
  `GET /__spindle/ready` `503` while the seed runs and `200` once it has ended, so a container
  healthcheck or a readiness probe needs no view row. Both answer without `--observe` and without
  waiting for a command; the seed reads `ended` only once its last entry's command has returned,
  from the first request where `--state` records every entry done, and `running` again while a
  reset's seed runs. On a `--trusted-caller-header` run both require the proxy's secret, as every
  `/__spindle/` route does (`story:seed-readiness`).
- A served `run` answers `GET /__spindle/live` `200` while its thread answers a request it took
  or has asked for one within 60 s, and `503` once it has done neither, and drains on SIGTERM or
  SIGINT: `GET /__spindle/ready` reads `503` as the signal arrives, each request arriving from then
  on is answered `503` at once, the command under way finishes, and the requests already waiting
  are answered with their outcomes for up to `run --drain <seconds>`, 20 by default, before the run
  exits 143 or 130; a reset among them is answered `503` and empties nothing. Before, every
  request still waiting at the signal was answered `503`; `--drain 0` keeps that
  (`story:health-and-graceful-drain`).

### Changed

- `run --console <on|off>` (or the setting `SPINDLE_SETTING_CONSOLE`) turns the console routes
  (`POST /api/reset`, `GET /api/events`, `GET /api/model`, `GET /api/served`) on or off on every
  listener. Off, each answers `404` as an unrouted path does, whatever secret the request carries,
  and the routes the specification publishes and `/__spindle/` are served as before; a route
  they publish at a console path still exits 1 before listening, the console on or off. The
  setting is ignored where `run` serves no HTTP, `--scenario` included. Without either, a run
  listening on loopback serves the console as before, and a run whose `--address` is off
  loopback no longer serves it, where it answered every request carrying the proxy's secret
  (`story:console-routes-off`).
- `spindle_kernel::Origin` has a new public field `cause`, and `spindle_kernel::Committed` the
  new public fields `outcome` and `instances`: a crate that builds either as a struct literal
  now names them (`cause: None`, `outcome: None`, `instances: Vec::new()` for what it built
  before) (`story:events-record-their-caller`, `story:entity-event-history`).

### Fixed

- `run --scenario` names the divergent step of a scenario whose command returns a one-time
  response (`one_time_response:`), where it ended in an error: each prefix the bisection replays
  keeps only the one-time event windows anchored to its own steps, the origins it invokes and the
  required origins it selects, and carries no trace where none is required, so ESS 0.99.1 admits
  it instead of refusing it with `InvalidOneTimeResponse`
  (`story:one-time-response-admission`).
- `run` refuses, with exit 1 before anything runs, an environment that binds an external cause to
  an implementation it does not provide, naming the capability and the name; it accepted any name
  and answered the cause as `operator-prompt`. `run` provides `operator-prompt`, `decisions-file`
  and each `[http.<name>]` call the environment declares
  (`story:environment-binds-external-decisions`).

## [0.22.0] - 2026-11-27

### Added

- A view filter that compares a parameter with a literal of its type (`param.label == ""`,
  `param.assigned == false`, `param.direction == all`), reads the count of a list parameter
  (`param.kinds.count == 0`), tests a text field, a text parameter or an element of a list
  parameter with `equals_ignore_case` or `in_ignore_case`, alone or under `trimmed`, or reads a
  member of an element of a list field (`exists g in groups: (g.id == param.group)`,
  `defined(g.name)`, `g.id == w` for an outer list-parameter binder `w`) is served, where the view
  was refused whole and its route answered `501`. Each answers the rows ESS 0.99.1's interpreter
  answers, with each parameter left out and given; a comparison with a parameter the read left
  out is unknown and refuses the read unless a guard such as `not defined(param.x)` decides it.
  Any other leaf still refuses the view whole, naming its filter
  (`story:view-filter-parameter-literal`).
- `run` reading stdin fires the specification's event bindings, routed as a served run routes
  them, on its one store: each command a binding maps a line's events to runs in the same step and
  prints its result after the line's own, with `"caused_by": {"line": <n>, "binding": "<id>"}` and
  `"attempts"`, and its events fire bindings in turn. A bound command that is refused or does not
  run fails the run after the last line. `--drop-retries` is accepted on stdin, where it was
  refused. A binding a served run refuses (such as `on_failure: escalate`) now stops a stdin run
  with exit 1 before any line is read, where it was ignored; a specification that declares no
  component routes its bindings as the one implied component (`story:stdin-run-fires-bindings`).
- `run` reading stdin takes an arrange line, `{"arrange": [{"entity", "identity", "state",
  "fields"}]}`, that writes those rows before the next line, read as a reset's world reads them
  and checked against each entity's invariants, all or none; a seeded mint never mints an
  identity one wrote. A command's input may name a value an earlier line answered with
  `{"$line": <n>, "pointer": "<JSON pointer>"}`, such as the identity line `n` minted; a reference
  to a line not answered before it, or to a pointer its answer lacks, rejects the line
  (`story:stdin-arrange-and-line-references`).
- A command whose `ess-http/1` binding reads some input fields from the query string beside its
  `json` or `form` body (`request: {query: [input.<field>, ...]}`) is served, where its route
  answered `501`. Each listed field is read from the query string under its wire name as ESS
  0.99.1's served application reads it, a `List<T>` field from its key repeated
  (`tags=a&tags=b`), and joined with the body's fields; the command runs on the joined input. A
  body member or key naming a listed field is refused `400`, whether the query carries the field
  or not, and so is a query key no listed field names under `unknown: refuse`, or one given twice
  (`story:query-input-beside-body`).
- A served `run` that names a command reading caller attributes not served, because the run
  neither fixes a caller nor has each request prove one, prints one more stderr line naming both
  ways to serve it: `--fixed-actor` with `--fixed-caller`, or `--trusted-caller-header` with
  `--trusted-caller-secret`. The route's reason, its answer and `GET /api/served` are unchanged
  (`story:caller-attributes-on-loopback`).
- A command an event binding invokes that is refused, by an outcome that declares an error or by
  the kernel, is listed in the record of the request that led to it, under `refused_bound`
  (`spindle.observe.RefusedBound`): the binding, the component, the command, the command whose
  event the binding carried (`caused_by`), the refusing outcome and its error, or the kernel's
  error kind, and the attempts, never a value of the error's fields; and counted as
  `spindle_bound_refusals_total{binding, command, refusal}` in `GET /__spindle/metrics`. The log
  stays `spindle-requests/1`, and `GET /api/events` still lists only the events the run committed.
  `spindle_host::Failed` and `RefusedCommand` carry `caused_by`, and `Failed` the kernel's error
  `kind`; `spindle_channel::Sender::next_delivery` reads the id the next envelope carries
  (`story:refused-bound-command-recorded`).
- A value (`{related: …}`), a `when_related:` guard or a row set over an entity another component
  owns is read from the owner's store where both components run in one process (`run` reading
  stdin, a served `run`), and answers what ESS 0.99.1's interpreter answers, where it was refused
  as unsupported and `admit` listed it as not served. `admit --component` and `play --component`,
  where the owner runs in another process, still refuse it by name, naming the entity, its owner
  and the running component. A write of another component's entity, an `affects:` entry, a
  subject or the rows of `instances:`, is refused by name in every run, where nothing refused
  it and it wrote the running component's store, where no read of that entity looks. The
  kernel's `takes_reaching`, `runs_reaching` and `execute_reaching` and the ingress's
  `Surface::reaching` take the components the store reaches
  (`story:cross-component-related-reads`).

### Fixed

- A command names an `Integer` identity whatever its spelling: one sent as `1.0` finds the row
  created as `1`, and the reverse, as ESS 0.99.1's interpreter reads both as one value, where it
  answered that no row has the identity. The kernel writes every `Integer` of a command's input as
  the integer once ESS admitted it (through `Optional`, newtypes, lists, maps, struct members and
  union payloads), so the row, its identity and the event payload hold `1`, and writes a caller's
  `Integer` attribute read by `{caller: …}` the same way; the walk a reset's world uses is the
  kernel's, `spindle_kernel::integers`. A durable row a command created with `1.0` before this
  change is keyed `1.0` and is no longer found; it is not migrated
  (`story:integer-identity-any-spelling`).
- The `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` archives run on glibc 2.17 and
  newer, where 0.21.0's needed `GLIBC_2.39`: `release.yml` links them through `cargo auditable
  zigbuild` against glibc 2.17, fails the row on any newer `GLIBC_` symbol version (`objdump -T`)
  and runs `--version` in `debian:bookworm`. A new archive,
  `b10x-spindle-<version>-x86_64-unknown-linux-musl.tar.gz`, carries a static binary, checked for
  no `INTERP` and no `NEEDED` and run in Alpine; the SBOM covers the five targets and
  `SHA256SUMS` the five archives (`story:release-linux-glibc-floor-and-musl`).

- A guard that reads a present `Map` input, stored field or caller attribute with `.count` or a
  quantifier (`scores.count > 0`, `exists: {in: scores, as: s, that: s > 5}`, `forall:`) is
  decided as ESS 0.99.1's interpreter decides it, where the kernel refused the command as
  undecidable and the served route answered `501`: a value whose declared type is a `Map` binds
  `<path>.count` and its values at `<path>.<index>` in key order, as a list does, and no key at
  any path (`story:map-input-guard-facts`).

- A `when_related:` row-set guard whose `where:` or `forall:` walks the rows of another entity,
  `exists: {in: {entity: …}, as: …, that: …}`, is decided as ESS 0.99.1's interpreter decides it,
  where it was refused at start: every stored row of the walked entity is read with the
  candidates, and a write to it between that read and the commit refuses the command as a
  conflict, as a write to the guard's own entity does. A rows quantifier in an `affects:` or
  `instances:` filter stays refused, as ESS refuses it (`story:related-selector-rows-quantifier`).

- The six wasm lanes of `task check` share one compile-cache key and each ends within 120 s on an
  emptied `target/`, where the Node lane ran 626 s: the `wasm-bindgen-test-runner` runner moves
  from the three test lanes' environment to `.cargo/config.toml`
  (`[target.wasm32-unknown-unknown]`), the workspace `serde_json` takes the `alloc` feature that
  `wasm-bindgen-test` asks for, so `cargo test` and `cargo build` compile the ESS crates once, and
  `check:the_static_bundle_builds` builds `spindle-wasm` in `wasm-gate` itself (`task web` still
  builds the release profile). A new step, `check:the_wasm_lanes_share_one_cache_key`
  (`scripts/wasm-cache-key.sh`), fails when the Taskfile sets a `CARGO_*` variable, when a lane
  builds in a profile other than `wasm-gate` (the lint: `wasm-lint`), when one of the six lanes is
  not run under `scripts/within.sh 120` or holds no wasm `cargo` command the script reads, or when
  `.cargo/config.toml` names no wasm runner (`story:wasm-lanes-within-budget`).

- `run --seed` on a `--state` directory applies the seed once, where every start sent every entry
  again and an entry that updates, moves or removes a row changed it a second time. `seed.json` in
  the state (`0600`, replaced whole on each write) records the seed file's `sha256:` digest, the
  entries sent and those rejected, after each entry: a restart with the same file sends the
  rejected entries again, exiting 1 again where one still is, then the entries not yet sent,
  remembering the request ids of those sent before; it prints that the seed already ran once every
  one is done. One with another file exits 1 before listening, naming both digests, unless the
  state holds no row. A state without `seed.json` gets the whole seed, then the record. A reset
  with no world records 0 entries done before it sends the seed again; one with a world records
  every entry done; one by a run without `--seed` removes the record
  (`story:seed-once-on-durable-state`).

- A served `run` that receives SIGINT or SIGTERM, or whose seed ends having rejected an entry, takes
  no further request and answers every client before it exits, where it took one more exchange
  after a seed entry, a reset taken there emptied a `--state` and was never answered, and an
  answer handed over just before the exit could reach its client as a closed connection. A
  request still waiting is answered `503`; a reset whose seed the signal cuts answers `200` once
  the entry under way is done, `seed.json` counting the entries done. `Listener::close` in
  `spindle-ingress` answers each queued request `503` and writes every answer handed back before
  its thread ends (`story:serve-loop-signal-exit-answers`).

### Fixed

- A command whose `when_related:` guard reads the rows of an entity another component owns (a row
  set selecting it, a rows quantifier walking it, or a row an input names) is refused by name at
  start, naming the entity, its owner and the running component, as a value read from such an
  entity is. It was decided over the running component's store, which keeps none of those rows,
  where ESS's interpreter reads them (`story:related-selector-rows-quantifier`).
- A guard over an `Optional` field the held instance, a `when_related:` row or the input never
  wrote is still `undecidable` where ESS 0.99.1's interpreter selects no outcome, and its refusal
  now names the guard, the absent field and the way out, such as "`label == mine` is unknown on a
  `desk.ticket.Ticket` row where `label` is absent; write `defined(label)` in the guard to rule
  such a row out", where it read "…is undecidable over the held instance and the input". The
  error code and `run`'s status are unchanged (`story:guard-over-absent-row-field`).

- `run --clock <RFC 3339>` starts a run reading stdin, serving HTTP or replaying `--scenario` on
  a manual clock at that instant, where every mode read the system clock; reading stdin, a line's
  `"at": "<RFC 3339>"` moves the clock forward before its command runs, and an instant before the
  clock's, or `"at"` without `--clock`, rejects the line and leaves the clock where it stood.
  `run --mint-seed <n>` mints every identity and generated value from that seed from the first
  command on, reading stdin, serving HTTP or replaying, so the same commands mint the same
  identities, never one an instance of the kept state already holds; a served reset whose world
  carries `mint` mints from that until the next reset, and one whose world has none mints from the
  run's seed again, from its first draw. An environment that binds `identity.mint` to `seeded`
  runs on stdin with seed 0 without the flag, and serves HTTP given the flag, where it was
  refused. `Host::seeded` holds the run's seed, and `HostTarget::clocked` opens every host on a
  given clock and seed. No `run` fires a periodic binding (`story:clock-and-mint-in-every-mode`).

### Fixed

- `run` reading JSON lines on stdin exits 1 when a line was rejected (not JSON, naming no
  declared command, its input not admitted, its external cause unanswered, or refused by the
  kernel before an outcome), after it answered every line, and names each rejected line on stderr
  by its place in the input; it exited 0 whatever the lines did. A line answered by a declared
  outcome, a refusing one included, is not rejected. A seed entry the host or the kernel refuses
  before an outcome, such as `not_granted`, is counted `rejected` in the seed's end line, apart
  from the declared refusals still counted `refused`, and a seed that ends with one stops the
  served run with exit 1; `spindle_seed_commands_total` counts it under `refused`
  (`story:run-fails-on-rejected-line`).

### Fixed

- `run --scenario` prints on each timeline act's line what its command answered: `outcome
  <name>`, with `error <name>` where the outcome carries a declared error, `undeclared` or `not
  granted`, beside `holds` or `diverges`. An act that states no `outcome:` and is refused printed
  `holds` alone; it still holds and exits 0, as ESS 0.99.1's runner passes it, and now names the
  refusal. `HostTarget::answered` lists what each command of the scenario answered
  (`story:scenario-act-without-outcome`).
- `run --scenario` replays a specification that declares no component, the way `run` executes it
  from stdin, where every act diverged with `no component accepts <command>` and the run exited 1.
  It runs as one implied component, `implied`, that owns every domain, accepts every command and
  publishes every event, compiled by ESS beside the specification's files
  (`spindle_spec::load_with_implied_component`). Admission now derives that component's
  requirements, so an environment that lacks one refuses the replay with exit 3, printed as `run`
  prints it: the capabilities it lacks, naming no component. A specification that declares components replays on its unchanged model and still routes by
  `accepts:` (`story:scenario-without-components`).

## [0.21.0] - 2026-11-26

### Added

- A view that declares `paging:` is served, where it was refused at start. A read that sends
  neither the page nor the size answers every row; one that sends both answers that page of the
  rows in `order_by` order, ties in identity order, as ESS 0.99.1's interpreter cuts it, with
  `total` beside the rows only where the view declares `total: true`. A page without its size or
  a size without its page, a negative value, a page below `first_page` and an offset that
  overflows answer `400`, and the conformance target reports them unsupported. `Host::listed_with`
  and `Reader::listed_with` answer the rows with the total (`story:view-paging`).
- A creation whose identity is a bare `String`, an `Integer` or an `Integer` newtype without
  invariants mints it, where it was refused at start: a bare `String` as a UUID's text with no
  prefix, an `Integer` drawn from a UUID as a generated `Integer` is, drawn again where an
  instance already holds it (at most one draw more than the entity's instances, as ESS's
  interpreter draws), and never one a reset world's row holds when the world seeds the mint. A
  `Bytes`, `Timestamp`,
  `Decimal`, `Duration`, enum, struct, `Boolean` or `List` identity is still refused. A value
  source with a fallback, `{input: f, else: <literal>}` or `{input: f, else: input.g}`, answers
  the input, else the literal or the other input, as ESS 0.99.1's interpreter does, where it was
  refused (`story:identity-mint-types-and-fallback`).
- A decisions file holds `[[rules]]`, each naming a command, one of its external outcomes, the
  answer and, in `when`, values the command's input must hold (`"input.<field>"`, dots for a
  struct's members; a string, an integer or a boolean). The first rule in file order whose every
  entry holds answers the request, before the command's table and the top-level answers; an
  input the request leaves out holds no entry. A reset's world carries the same array under
  `decisions.rules`. A rule over a command, outcome or input the specification does not declare,
  or a value not of the input's type, is refused at load, naming `rules[<index>]` and the entry.
  `run`, the Node export and the Service Worker read rules alike, and a reset keeps the
  decisions file a Node instance was created with (`story:decisions-rules-on-input-predicates`).
- A pull request that changes only `.engineering/` and Markdown outside `website/` passes `Gate`,
  `macOS`, `PostgreSQL` and `Build documentation` without building or testing; one that also
  changes `website/` builds and checks the site and skips the build and test steps of the code
  jobs. `scripts/changed-paths.sh` holds the one path list every job reads, and the design pages
  under `docs/design/`, which tests read, count as code
  (`story:planning-only-prs-skip-tests`).
- The test step of `task check` and of CI's `Gate` runs under cargo-nextest: a test is killed at
  60 s (`.config/nextest.toml`), the step after its build fails over 120 s (`scripts/within.sh`)
  and prints its ten slowest tests. Dependencies build at `opt-level = 1` in the dev profile,
  which cut the summed test time of the conformance, kernel and CLI binaries from about 935 s to
  about 240 s; a kernel case compiles its fixture once rather than per command, the
  stuck-collector case sends 20,000 frames rather than 200,000, and the transport, metrics-read
  and concurrent-reads cases bound a second or more, not milliseconds
  (`story:test-step-within-budget`).
- The six wasm lanes of `task check` build in the `wasm-gate` profile (the dev profile without
  debug info or incremental compilation, dependencies at `opt-level = 0`) in place of the release
  profile and the dev profile, and each runs under `scripts/within.sh 120`. On an empty profile
  directory the Node lane took 212 s in the release profile and takes about 100 s; the build and
  the lint of `check:the_wasm_build_of_the_host_succeeds` run side by side, the lint in the
  `wasm-lint` profile. The `wasm-bindgen-test-runner` lanes time a test out at 60 s, not 120 s.
  `task web` still builds the release profile (`story:wasm-lanes-within-budget`).

### Fixed

- A command whose outcome emits an event no component lists under `publishes:` is served, where
  its route answered `501` "does not publish" after the row and the event were written. The event
  is committed with the write and listed by `Host::published` and the response's `published`, as
  ESS 0.99.1's interpreter lists every emitted event, and is not handed to the channel. A
  published event the same command emitted is sent with the command, where it waited in the
  outbox for a later one. An event its component does not publish but another component does is
  still refused by `Sender::publish` and not delivered
  (`story:command-with-unpublished-event-served`).
- A row a reset's world loads answers its `Integer` fields as integers, where `"amount": 1` was
  listed as `"amount":1.0`. `spindle_host::read_world` writes every value the model types `Integer`
  in a row's identity and fields as the integer, through `Optional`, newtypes, lists, maps, struct
  members and union payloads, so `1` and `1.0` name one row and a reference spelled either way
  finds it; every other value is held as the world spells it. An `Integer` that is not an integral
  number within 64 bits is refused, naming the row and the field, as before. `run`, the Node export
  and every host that loads a world answer alike. A command's input is still held as its caller
  spells it: a row `Submit` created from `"amount": 1.0` lists `"amount":1.0`
  (`story:world-row-integer-fields`).
- `POST /api/reset` with no world on a run started with a seed (`run --seed`, or the environment's
  `[seed] file`) submits the seed again, from its first entry to its end, before it answers, where
  it emptied the store and left the seeded rows gone. The end line then gives the counts of that
  seed run alone; `spindle_seed_commands_total` goes on counting across resets and never falls,
  and the reset is still counted in `spindle_resets_total`. A reset drops the entries of a seed
  run not yet sent, so a reset whose body gives a world loads that world alone and does not submit
  the seed. SIGINT or SIGTERM during a reset's seed stops the run between two entries
  (`story:reset-reapplies-seed`).

## [0.20.2] - 2026-11-25

### Added

- The Node export takes fixed actors: `Spindle.create` reads `fixedActors`, a list of
  `{ actor, caller }`, as `run --fixed-actor` with `--fixed-caller` takes them. Each served
  operation is sent or read as the first fixed actor its grant names, and one no fixed actor may
  run answers `403` "not granted", naming the first. `create` refuses an actor given twice, an
  actor the specification does not declare, and a caller its binding refuses, with `run`'s
  reason; `run` and the Node export check fixed callers with the same function
  (`Caller::fixed`) (`story:node-export-fixed-actor`).

## [0.20.1] - 2026-11-25

### Added

- A view filter may hold `always` and `never` anywhere a leaf is read, inside a quantifier
  among them (`not (exists t in param.tags: (always))`), and may read a member of a struct field
  of the row, the identity's own members among them (`key.integration == param.id`). Both are
  evaluated by ESS and answer the rows ESS's interpreter answers, where the view was refused whole
  and its route answered 501 (`story:view-filter-always-and-key`).

### Fixed

- A view route answers each row under its fields' wire names (`{name: job_id, wire: jobId}`
  answers `jobId`), an enum variant in its wire spelling and a struct's members under their wire
  names, as the row schema ESS projects declares and ESS's generated servers answer; 0.20.0
  answered the model names (`story:view-field-wire-names`). View parameters were already read
  under their wire names.

## [0.20.0] - 2026-11-24

### Added

- The Node export, `spindle-node`: the host compiled to WebAssembly and bound by
  `wasm-bindgen --target web` into an ES module that Node 22 loads from bytes, with no file,
  socket or thread of its own. `Spindle.create` opens a specification from its sources, an
  environment whose stores are all bound to `memory` (`ingress.network` bound to `node`,
  `examples/environments/node.toml`), a decisions file or `answerDefault`, and an optional
  `ess-http/1` binding, and refuses what `run` refuses before listening. `notServed()` lists the
  lines `run` prints before it listens; `handle` answers one request at a time through the router
  the loopback listener calls, console routes included, with plain objects in and out;
  `reset(world)` loads a world as `POST /api/reset` does; `dispose()` drops the instance.
  Several instances in one process share nothing. `task check:node_serves_a_specification`
  replays exchanges the loopback listener answers natively.
- `spindle-embed`: the opening of a host from texts and the mapping of an answer to its headers
  and body, shared by the Service Worker host and the Node export. `run`'s world reader is
  `spindle_host::read_world`, and the lines `run` prints before listening are
  `Surface::report`, so every host reads a world and reports what it does not serve the same way.
- `run --http` serves a view route whose `ess-http/1` body is `array`, `single`, `{<member>:
  array}` or `{<member>: single}` (ESS 0.99.0, beyond10x/ess#755), as ESS's generated servers
  answer it: the rows bare, the first row bare, or either as the one member of an object
  (`{"lockers": [...]}`); a `single` view holding no row answers the route's `empty` status and
  body, unwrapped. Each was named not served.

### Fixed

- A seed entry that repeats the request id of an earlier entry that was refused is submitted
  again and counted by what it becomes; it was counted already there though nothing was. A request
  id is recorded only for an entry that was applied or already there: a refusal left nothing, and
  what refused it may have changed since (two `RetireRole ghost` entries now end `2 sent,
  0 applied, 0 already there, 2 refused`).
- `play` and `deploy` stop with exit 1 on an environment document with a `[seed]` table, naming
  the table and the file, as `run` stops on a seed it would not submit. They submit no seed: `play`
  plays the rally match on a temporary state, and `deploy` hands the same document to every
  component's `play --component` process, where an entry for another component could not run.
  Before, both read the table and said nothing.
- 0.19.1 said the kernel runs `{related: {entity, where, field}}` "as ESS's interpreter reads
  it". That holds only for an entity the component running the command owns: the kernel reads only
  that component's store. Over an entity another component owns, ESS's interpreter reads the row
  and the kernel found none and answered `no_value` for every request. Such an outcome, and one
  reading `{related: {via: input.<field>, field}}` over such an entity, is now refused by name
  before anything is read (`unsupported: the value source … owned by component …`), and `admit`
  and `run` name it not served. A guard or an `affects:` entry over such an entity has the same
  limit and is not yet refused (`story:cross-component-related-reads`).
- The kernel reads what a `{related: {entity, where, field}}` selector selects only for the
  outcome selection took, once it acts. It scanned every selector's entity for every outcome
  before selecting, so a refusal paid a read of the rows (a feed read on SQLite) and an accepting
  outcome that reads no selector conditioned its commit on rows it never read.
- Spindle's own scenario `admission-refused` asserts that a refusal keeps no binding the decision
  sends (`satisfies: missing(bindings)`); it asserted nothing about bindings, so a refusal that
  stored them passed.

### Changed

- A path variable whose field is a `Decimal` or a `Timestamp`, or a newtype of one, is read as
  ESS 0.99.0's generated servers read it, now that ESS admits such a variable (beyond10x/ess#755):
  a `Decimal` segment's decimal text is the number it spells, where it was refused `400` as text
  (`"7.25" is not a Decimal`); a `Timestamp` segment that is not an RFC 3339 instant is refused
  `400`, where a command stored it and a view answered `501`. A `Uuid`, `Boolean`, `Duration` or
  `String` segment, and a newtype of one such as an id type over `Uuid`, was already read as the
  type, on a command route and a view route.
- ESS is pinned at 0.99.0 (the crates, the `ess` CLI CI installs and its checksum, and
  `requires: ess 0.99` in `ess/ess-inputs.yaml`); it was 0.98.0. The suite ESS synthesises from
  `ess/` is byte for byte the one 0.98.0 synthesised: 84 scenarios, all executed and passed,
  `conformance.toml` unchanged; the observe schema is unchanged and the observe types differ only
  in their header. What changes for an `ess-http/1` binding passed to `run --http`:
  - A route with `request: {unknown: ignore}` holds a member or key the path carries to the
    path's value: one holding another value is refused `400`
    (`query.<field>: the path carries this field with another value`), where a `query` or `form`
    route dropped it whatever it held. One holding the path's value is still dropped.
  - `unknown: ignore` beside a `json` body, which ESS 0.99.0 admits, drops a top-level member no
    input field names and holds a member the path carries the same way.
  - An outcome's `body: {<member>: response}` or `{<member>: response.<field>}` is answered as the
    object whose one member holds what `response` or `response.<field>` answers.
  - Named not served, each with its reason: a `multipart` request, `request.query`, a route's
    `limits` other than the 1 MiB Spindle reads, and a view with `representations` (CSV); a view
    answered under one member is served (Added). A binding-wide `limits` other than 1 MiB refuses the binding, as a
    binding-wide `refusals` entry does.
- ESS moves on to 0.99.1 (the crates, and the `ess` CLI CI installs and its checksum). Its fixes
  are in suite synthesis only, and nothing changes for a Spindle user: the suite ESS synthesises
  from `ess/` is byte for byte the one 0.99.0 synthesised, 84 scenarios, all executed and passed,
  and the observe types differ only in their header.
- For contributors: `ess/ess-inputs.yaml` requires exactly `ess 0.99.1`, and `Taskfile.yml` and
  `.cargo/config.toml` set `ESS_TOOLCHAIN` to it, so every `ess` a task or a test starts runs
  that release through the `ess` dispatcher, whatever release is installed. `task check` runs
  `scripts/check-ess-pin.sh`, which fails naming the file and both values when the requirement,
  either `ESS_TOOLCHAIN` or the CI workflow's `ESS_VERSION` differ.
- What a seed does not do: Spindle keeps no record of request ids, across starts or replicas, for
  a seed entry or any request. A restart applies nothing new only when every entry is a create
  guarded by `existing_instance:`; any other entry runs again on every start, so an update writes
  over later changes and a move is refused. `POST /api/reset` drops what the seed wrote and does
  not submit it again. README, the environment page and `run --help` say so; 0.19.1 said a restart
  on the same state applies nothing new. The gap is `story:request-id-idempotency`.
- TypeScript 7.0.2 and `@types/node` 26.6.6 in `ui/`, `web/`, `website/` and `website/ux/`.
  In `ui/` and `web/`, TypeScript 7's `tsc` checks only the build configs, `ui/dev`,
  `ui/src/api/types.ts` and `web/src/sw.ts`; the app sources, `.ts` and `.vue` alike, are checked
  by `vue-tsc` on TypeScript 6, through `typescript` aliased to `@typescript/typescript6`, because
  TypeScript 7.0 ships no compiler API. `website/tsconfig.json` drops `baseUrl`, which TypeScript
  7 removed, and `task website` and the documentation workflow now run the site's `typecheck`, so
  that change is checked.

## [0.19.1] - 2026-11-24

### Added

- The kernel runs a value `{related: {entity, where: <predicate>, field}}` (ess/22) in `sets:`
  and event payloads: the field of the one row of the entity the predicate selects, read from the
  store as it was before the outcome, as ESS's interpreter reads it. No row selected, or more than
  one, gives `no_value` and writes nothing; a row the predicate leaves unknown is undecidable.
  Before, every outcome carrying one was refused as unsupported. A predicate reading `payload.`
  or walking the rows of an entity, and the value in an error's fields, stay refused. Works on the
  memory, SQLite and PostgreSQL stores (`story:related-row-selected-by-predicate`).
- `run --seed <file>`, or `[seed] file` in the environment document, names a JSON array of
  entries `{"command", "input", "actor", "caller", "request_id"}` that a served run submits on
  every start, after its stores open, one at a time in the file's order between the requests the
  listener hands over, each as its own actor and caller and never through the listener. Each entry
  counts as applied, already there (an outcome declared `existing_instance:`, or a request id an
  earlier entry carried, which is not submitted again) or refused; a refusal is logged with the
  entry, command, request id and error name, and the next entry is submitted. One line on stderr
  gives the counts when the seed ends, and with `--observe` `GET /__spindle/metrics` has them as
  the new family `spindle_seed_commands_total{counted}`. A file that does not parse, or an entry
  naming a command, input field or actor shape the specification does not declare, stops `run` with
  exit 1 before listening, naming the file and the entry. A run that reads stdin refuses a seed.
- Spindle's own specification lists three more authored scenarios: `admission-missing-provided`
  and `admission-refused`, for the two `DecideAdmission` outcomes ESS's synthesis cannot arrange
  (`ESS-SYNTH-003`), and `admission-admitted`, an admission that binds a required capability, which
  no synthesized scenario sends; `spindle.deployment.EnvironmentState` publishes `os` and `arch`,
  which `DeclareEnvironment` records and no view showed; `task check:conformance` executes 84
  scenarios, all passed (it was 79). A seeded walk of 150 command sequences sends every sequence
  to `HostTarget` and to ESS's interpreter and requires the same answers and view rows, the same
  answers twice, and that a step answered `already-ended` changes nothing
  (`docs/hardening/2026-11-23.md`).
- A view filter that tests a text field with `contains`, `starts_with` or `ends_with` against a
  text parameter or literal, `address: {contains: {param: text}}`, is served on every store, with
  the rows ESS's interpreter answers: the match is byte for byte and case-sensitive, the empty text
  matches every row, an `Optional` parameter left out holds no row, and a field the row does not
  hold refuses the read. `admit` and `run` named such a view not served, and its route answered
  `501`.
- `conform` reads a view with the parameters a scenario gives, so a scenario that queries a view
  with parameters executes; it was counted unsupported.

### Fixed

- An `Optional` event field copied from a stored field the row holds as `null` (`{subject: …}`,
  a changed, related or selected row's field) is carried as `null`, as ESS's interpreter carries
  it, where Spindle left it out. An `establish` step's `null` is now held as `null` rather than
  dropped, so a replayed scenario stating `null` for such a field passes. An event field declaring
  `presence: null_when_absent` is carried as `null` where its source is absent; any other absent
  field is still left out, as ESS leaves it out. View rows are unchanged: they follow a different
  ESS rule, tracked in `story:view-rows-absent-optional-fields`
  (`story:event-payload-absent-optional-null`).

### Changed

- Spindle's own specification: `spindle.placement.Resources` declares that no resource is below
  zero and that `vcpus` fits 32 bits, as `spindle_target::Resources` holds them; a
  `DeclareTarget` or `PlanInstance` with a negative ceiling or request is refused before anything
  is written, where it was declared or planned. The outcomes that answer
  `DeploymentStateConflict` and `InstanceStateConflict` now declare that `state` is the held
  state, and the one that answers `TargetAlreadyRetired` that `target_id` is the input's. The
  kernel already filled them from the row; ESS's interpreter left them out, and no scenario
  checked them. The observe schema and types regenerate:
  `Resources.vcpus` is an `i64` in the Rust types, with the bounds in the schema.

## [0.19.0] - 2026-11-23

### Added

- An `external:` refusal declared `before_row: true` runs: the kernel asks its cause among the
  input refusals, in declaration order, before it reads the addressed row, and answers the refusal
  for a row that exists or not, reading no row, as ESS's interpreter answers it. It was refused
  as unsupported.
- A `when_related: {via: input.<list>, exists: false}` guard over a `List` of references runs: the
  kernel reads the row each element names and takes the branch where any names no row, an empty
  list naming none, and `{missing: input.<list>}` reads the first such element in list order, as
  ESS's interpreter decides and answers it. It was refused as unsupported.

### Changed

- ESS is pinned at 0.98.0 (the crates, the `ess` CLI CI installs and its checksum, and
  `requires: ess 0.98` in `ess/ess-inputs.yaml`); it was 0.97.3, and 0.97.4 on `main` since.
  ESS 0.98.0 refuses an ordering comparison over an enum and an `exists: false` branch declared
  below a refusal it answers first; neither occurs in `ess/`. The suite ESS
  synthesises still has 79 scenarios, all executed and passed, `conformance.toml` is unchanged, and
  the observe types differ only in their header.
- The PostgreSQL store builds on eventlog 0.10.0; it was 0.9.4. Its tables are a new schema
  edition: on a hosted database (`database_ca`), run `b10x-spindle store migrate` with the role that
  owns the schema before `run`, which refuses the tables of an earlier release until then, and
  again after restoring the database from a backup.
- The serving role on a hosted database holds `SELECT` and no `INSERT`, `UPDATE`, `DELETE` or
  `TRUNCATE` on `spindle_<component>_schema_version`, `_projection_registry` and
  `_settlement_floor`; `run` refuses a role that can write them. A deployment that granted DML on
  every table revokes it on these three after `store migrate`:
  `REVOKE INSERT, UPDATE, DELETE, TRUNCATE ON <schema>.spindle_<component>_schema_version,
  <schema>.spindle_<component>_projection_registry, <schema>.spindle_<component>_settlement_floor
  FROM <serving role>`. `store migrate` adds two tables per component: grant the serving role
  `SELECT`, `INSERT`, `UPDATE` and `DELETE` on `spindle_<component>_group_batches` and only
  `SELECT` on `spindle_<component>_settlement_floor`.
- Dependencies: `toml` 1.2 (was 0.9), `signal-hook` 0.4 (was 0.3), `base64` 0.23 (was 0.22) and
  `ruzstd` 0.9 (was 0.8); every other crate at its latest compatible version, and the npm and pnpm
  lockfiles of `website/`, `website/ux/`, `ui/` and `web/` at the latest versions their ranges
  admit, Playwright at 1.65.1 in `website/ux/`.

## [0.18.0] - 2026-11-22

### Changed

- ESS is pinned at 0.97.3 (the crates, the `ess` CLI CI installs and its checksum, and
  `requires: ess 0.97` in `ess/ess-inputs.yaml`); it was 0.92.0. The suite ESS synthesises still
  has 79 scenarios, all executed and passed, `conformance.toml` is unchanged, and the observe types differ
  only in their header.
- `check`, `capabilities` and `admit` no longer read the authored scenarios `ess-inputs.yaml` lists
  under `scenarios:`; the manifest and every file it lists are still checked, so a listed scenario
  that is missing is still refused. `conform`, `run --scenario` and every other command read them
  as before (`spindle_spec::load_model`, `Model`).
- A write of several rows on the SQLite store reads the version of every row that rests from its
  folded rows, caught up once, instead of two blocking log reads per row: renewing 24 rows makes as
  many log calls as renewing one. A row another writer moved is still a conflict naming it.
- Checking a row against its entity's invariants builds no facts where the entity declares none.
- `conform --suite` runs the supplied suite without synthesising one first, and `HostTarget`
  admits the specification once and shares the compiled model with the host of every scenario,
  each with fresh stores.
- A decision call leaves the host only over verified TLS. An `[http.<name>]` call to an
  `https://` URL is made over TLS, the server's certificate verified against the platform's trust
  roots, or against the PEM file a new optional `ca_file` key names; a certificate that does not
  verify fails the call before the request, and with it the bearer token, is written. A plain
  `http://` URL is accepted only on loopback (`localhost`, `127.0.0.0/8`, `[::1]`); any other is
  refused when the environment document is read, naming the table, before any connection. Before,
  only `http://` was called, to any host.

### Fixed

- The control process bounds what one telemetry connection can make it hold. A line longer than
  `FRAME_LIMIT` (1 MiB) ends its connection after at most one byte past the limit is read; a
  connection with no complete frame for five send periods is closed; at most one reader per
  instance and eight more run, and a connection over that is closed at accept; the queue to the
  supervisor is bounded, and a frame it has no room for is dropped and counted
  (`Control::dropped_frames`). Before, each connection had a thread of its own, a line had no
  limit and no deadline, and the queue had no bound. The sender drops a frame longer than
  `FRAME_LIMIT` instead of sending it, and `Answers` keeps at most 16 answers (`RECENT_LIMIT`).

### Security

- A SQLite store creates a missing state directory `0700` and its database, lock, journal and WAL
  files `0600` on Unix, whatever the umask; a file or directory that exists keeps its mode. Before,
  under umask `0022`, the databases were created `0644`, readable by every local user.
- A record of `GET /__spindle/requests` keeps the route template as its `path` (`/loans/{id}`),
  never the raw path with its identifiers, and of a request no route serves the first segment
  only (`/loans/…`); a refusal's reason names the path the same way. Before, the raw path was kept
  beside the template.
- The startup line of `run --fixed-actor` names the fixed caller's attribute names, never their
  values. Before, it printed the caller as JSON.

## [0.17.0] - 2026-11-12

### Added

- A view filter that reads a field through a reference (`person_id.state == Active`), compares a
  field with another field of the row or of a referenced row (`person_id.name == holder`,
  `started_at > person_id.joined_at`), or a referenced field with a parameter
  (`person_id.team == param.team`), answers the rows ESS's interpreter answers for the same state,
  on the memory and SQLite stores, on the host's thread, through its reader and by identity.
  Before, such a view answered `501` "only a field compared with a literal of its type or ordered
  against `now`". A row whose reference is empty or names no row is left out where the filter is
  unknown only for that, as the interpreter leaves it out (`absent_navigation`). Each row a
  reference names is loaded once per read by its identity; the referenced entity is not scanned.

### Changed

- A `when_related:` row-set guard left open by stored rows its filter or `forall` test reads
  as unknown is still refused `501 undecidable`, as ESS's interpreter refuses it, but the refusal
  now says why: the predicate, the entity and each absent `Optional` field it reads, with the
  way out, `defined(<field>)` beside the comparison. It names no stored row and no count: the
  guard reads rows the request did not name. Before, it named only the outcome. `ExecuteError::Undecidable` carries
  this as `why`.

## [0.16.0] - 2026-11-12

### Added

- A view that declares computed fields (`expr:`) answers each row with the value ESS's
  interpreter computes over the row's own fields, by ESS's evaluator and the kernel's one
  computation of a value expression, the one an outcome's `{expr: …}` is written with: `null`
  where an `Optional` operand is absent or a divisor is zero outside `coalesce`, an `Integer` as
  a JSON integer and a `Decimal` as ESS writes it, beside fields read through a reference, on
  the host's thread, through its reader and by identity. A value ESS determines none of (an
  `Integer` past `i64`) refuses the read, as the interpreter refuses it. Before, such a view
  answered `501` "declares computed fields".
- An event payload that reads the command's own response (`{response: <field>}`), which the
  kernel refused as unsupported (`501`) "the value source response field", publishes the value the
  same request answers in that field, a struct member too. A creation whose identity reads it
  creates its row under the answered value, so a view lists the row under the id the request
  returned. The response is prepared where ESS's interpreter prepares it: before a creation takes
  its identity and its `sets:`, and after an existing row's `sets:` and `affects:`, before the
  events. A `sets:` value read through `{payload: <Event>.<field>}` from a published value that
  reads the response stays refused, as ESS's interpreter does not interpret it.
- A command outcome an `ess-http/1` binding declares response headers for answers them beside
  its declared status and body, as ESS's served application writes them, instead of `501`: a
  literal as declared, a source as the text of the scalar it reads (left out where that is
  absent), and a `WWW-Authenticate` challenge with each param a quoted string. A value read from
  the request or the outcome that a header cannot carry (a control character other than a tab,
  or a space or tab at either end of a plain header) is never written: the request answers `501`
  naming the header. A declared header never replaces one the listener writes itself.

### Fixed

- A PostgreSQL store reads back every event it committed, and its head is past them, while a
  transaction older than the write is open anywhere on the server. eventlog's feed withholds an
  event until every such transaction has ended, so `events_after` and `events_head` (and
  `GET /api/events`) answered none of the store's latest writes meanwhile; they now wait for the
  feed to answer the store's own last write, up to 30 s, and then fail naming the open
  transaction. Events of another writer of the same tables may still be answered late, never
  skipped.

## [0.15.0] - 2026-11-11

### Added

- The kernel runs an outcome that declares `when_state_changes: true` or `false`, which it refused
  as unsupported (`501`): the branch holds where its own move does, or does not, change the state
  the subject holds immediately before selection, and its `when:` holds too. It answers among the
  branches guarded by the held state, in declaration order, and a subject no row holds is answered
  by the command's `unknown_instance:` branch first, as in ESS's interpreter.
- A view that declares aggregate fields (`aggregate: {count: {}}`, `sum`, `avg` and the rest of
  ESS's functions), with or without `group_by`, behind a filter the host reads and with each
  measure's own `where:`, answers the rows ESS's interpreter answers for the same state: one row
  per group in the order of the group keys, one row without `group_by` even over no instance, a
  `count` or required `sum` `0` and an `avg` `null` over none, every field answered (`null` where
  absent, as ESS writes an aggregate row), integers answered as integers. It is read from the
  same one scan of the source's resting rows as any view, on the host's thread and beside it.
  Before, such a view answered `501` "declares an aggregation". A read of one row by identity of
  an aggregate view, and an aggregation beside a field read through a reference, stay refused.
- `run --address <IP>` serves HTTP on the IPv4 or IPv6 address given instead of `127.0.0.1`, so a
  container port can reach it; without it `run` still binds `127.0.0.1` only. A value that is not
  an IP address (a host name, a port, brackets) exits 2 before anything listens. The start line
  names the address bound, `{"listening": "<address>:<port>", ...}`. An address off loopback
  (anything but `127.0.0.0/8` and `::1`) requires `--trusted-caller-header` with
  `--trusted-caller-secret`, and without both exits 2 before listening; `--fixed-actor` is not
  enough. There every request without the proxy's secret is refused `403` before anything of it
  is read, on every route, the console routes and `/__spindle/` included, and is neither recorded
  in the request log nor counted. On loopback `run` answers as before. Instances `deploy` starts
  still bind loopback.
- A served `run` answers `GET /api/served`, a console route beside `/api/model`, with one row per
  command and view it routes: `component`, `name`, `kind`, `method`, `path`, `served` and, for
  one not served, the `reason` its start log prints, from the same place. The answer is
  `spindle.observe.ServedOperations`, with its schema and generated types. It is granted as
  `GET /api/model` is: a guarded listener asks for its token, and behind a trusted-caller proxy
  only a request that carries the proxy's secret is answered. The Service Worker answers it too.
  `admit` now prints, without serving, each view `run` would not serve, in the start log's words;
  it printed command refusals only. On one downstream specification that is 62 of 366 views
  (48 aggregations, 6 computed fields, 8 filters); all 520 of its commands are served.
- `GET /api/events?after=head` answers `{"events": [], "next": <cursor>}`, the cursor after the
  last event published, reading no event of the log (`story:events-head-cursor`). A downstream
  consumer with about 179,000 events had to page from the start to reach the end before it could
  poll. A read after that cursor answers what was published since. `limit=0` is still refused
  `400`. Each store answers the position it is at (`Store::events_head`, `Reading::events_head`):
  the memory and IndexedDB stores the position of their last write, SQLite and PostgreSQL the
  end of their feed, found in about twice the binary logarithm of its length single-event feed
  reads.

### Changed

- A page of `GET /api/events?after=<cursor>&limit=<n>` reads at most about `n` events from each
  store (`story:events-read-bounded`), where it read every event after the cursor's position and
  dropped all but `n`, so paging through a long log re-read the rest of it on every page.
  `Store::events_after` and `Reading::events_after` take a limit: the memory, SQLite, PostgreSQL
  and IndexedDB stores answer the first events after the position, write by write up to the write
  that brings them to the limit, which is read whole (`whole_writes`). A store that implements
  `events_after` adds the parameter. The range reads each store until it has `n` events after the
  cursor or none is left, so the pages still list every event in the order of the whole list.

## [0.14.0] - 2026-11-11

### Added

- The kernel runs an outcome that declares secondary effects (`affects:`), which it refused as
  unsupported (`501`): after the subject's own move, update or removal, each entry selects the rows
  of its entity whose `where:` holds in the store as it was before the outcome, the subject
  excepted, and moves them (a row outside the move's `from` states is skipped), removes them or
  writes its `sets:` into them, entries in the order written. Every row left in place is checked
  against its entity's invariants, and the subject and every row land in one write group on every
  store, or nothing is written. A row of an entity an entry selected from, written by another
  command between the selection and the write, refuses the command as a conflict and writes
  nothing, whatever the group's writes are: removals only, or the subject's removal alone where
  no row was selected. An entry over an input list (`each:`) and a filter walking another
  entity's rows stay refused.

- `store.durable` bound to `postgres` keeps each component's state in an operator's PostgreSQL
  (13 or later), through `eventlog-postgres` at the pinned eventlog tag, rows and events encoded as
  the SQLite store encodes them and under the table prefix `spindle_<component>`, so components
  share one database apart. `run` (served) reads the settings `database_url` (required, never
  printed), `database_ca` (a PEM CA bundle: TLS with `sslmode=require`, the server verified
  against it; required off loopback), `database_schema` (`public`), `database_pool` (4 per
  component) and `database_connections` (required with `database_ca`: the database's connection
  budget available to this deployment, at least components x `database_pool` + 1, and not the
  serving role's `CONNECTION LIMIT`) from `SPINDLE_SETTING_<NAME>`. Without `database_ca` a
  loopback or Unix-socket database is opened isolated and its tables created; with it, `run`
  opens with a DML-only serving role and exits 1 before listening on an owner role (naming the
  DDL rights it refuses), a role whose `CONNECTION LIMIT` is outside 1 to components x
  `database_pool`, and a budget below components x `database_pool` + 1: one component at pool 4
  takes a role limited to 4 and `database_connections` 8. A malformed `database_url` or
  `database_schema` is refused naming that setting, as is a `database_url` naming no host or
  holding an `@` other than the one ending its user info before the host (an `@` in the user
  name, the password or the query string not percent-encoded as `%40`), printing none of it; a
  server that cannot be reached is named by host and port, with `database_ca` and the certificate
  as a cause where it is set. A scan reads the entity's own stream and then one event per
  instance, up to 1,000 instances and about 32 MiB of rows to one `read_many` call of eventlog,
  each a bounded read that takes no lock, so a transaction
  left open elsewhere on the server never delays it, another process's commits on the same tables
  never wait for it, and it holds the entity's rows in memory, not the log. The rows the host
  counts when the store opens (`Store::counts`, for `spindle_entity_rows`) are read from each
  entity's own stream alone, no row read. Its reading handle (`Store::reading`) reads through the
  store's own pool beside the writer, one statement per connection taken and no lock held, and
  opens no connection beyond `database_pool`. Reads beside the writer are capped at
  `database_pool` - 1 (1 with a pool of 1), scans and reads of a related field alike, so a
  connection is always left for the writer; a read over the cap waits its turn, in arrival order,
  and fails with a store error only after 30 s. The connection budget is unchanged and `GET`
  views, `/api/model`, `/api/events` and `/__spindle/*` read a postgres-bound component off the
  host's thread as they read a SQLite one; a reset, which empties its tables in place, waits for
  the reads already running, and reads wait for the reset. The new `b10x-spindle store migrate <spec>
  --environment <env>` creates every postgres-bound component's tables with the owner role,
  idempotent (a second one started meanwhile waits for the first), one JSON line per component.
  The example environment is `examples/environments/postgres.toml`. `task check:postgres` runs the
  database cases against `SPINDLE_TEST_DATABASE_URL` and `SPINDLE_TEST_DATABASE_CA`, and CI's `PostgreSQL` job
  runs it on PostgreSQL 17 with TLS. `run` reading stdin refuses `postgres`.
- `b10x-spindle state move --from <dir> <spec> --environment <env>` moves the state a `run
  --state` directory holds into the PostgreSQL tables of every component bound to `postgres`, with
  the settings `run` reads: each `<component>.sqlite`, opened without creating anything, appended
  in commit order, one transaction per write it recorded, so every stream keeps its versions and a
  command decided after the move names the version the directory's last write left. It exits 1,
  writing nothing, when the directory lacks a component's file, when a file holds a JSON string or
  key with U+0000, which the SQLite store keeps and PostgreSQL refuses (every file is read before
  connecting; the refusal names the component, the stream and where), or when a component's
  tables already hold the stream of an entity the specification declares or the file holds, or
  the mark of a partial move: one read of each stream's last version, which writes nothing and
  does not grow with the log, also while a transaction is open elsewhere on the server; on a
  loopback database a component's missing tables are created only after every check passed, so a
  refused move creates no table. A move holds two connections of its role at once, the schema's
  lock and one component's tables in turn, so a role `run` serves two components or more with
  moves them; a role whose `CONNECTION LIMIT` is 1 exits 1 before the tables are read, naming the
  two connections, and a connection refused as one too many is tried again for 5 s. One move
  at a time writes into a schema: a move holds a PostgreSQL advisory lock on its schema from
  before that check to after its last append, and a second move into the schema waits up to 5 s,
  then exits 1 naming the other move, writing nothing. A file written by 0.7.0 to 0.10.0 arrives
  in this release's form, each write's `spindle.written` event naming the instances it left
  (event schema 2), so its scans read the entity's stream; a file holding writes of a release
  before 0.7.0, which recorded no entity version, arrives with its log marked (`spindle:log`
  `unnamed-writes`, before its first write), so its scans read the whole log and miss no row. It
  prints one line per component (`component`, `streams`, `events`). Spindle is stopped first; a
  move that fails partway leaves a partial copy the next move refuses.
- The kernel computes a value written as `{expr: "<expression>"}` in `sets:` and in an event's
  `payload:` (ess/27, `story:kernel-value-expressions`). Such an outcome was refused as an
  unsupported value source and answered 501; a downstream consumer's specification had 7. The value
  is computed by ESS's own evaluator over `input.<path>` and `subject.<field>` as the row held it
  before the outcome, so Integer arithmetic, a Decimal quotient and `round(…, half_even)`, a
  Timestamp moved by a Duration, and `coalesce` answer exactly as ESS's interpreter does. A zero
  divisor or an absent `Optional` leaves the field absent unless `coalesce` supplies a value; a
  result past a bound (an Integer past 64 bits, an instant past the year 9999) is never wrapped:
  the command determines no value and commits nothing. An expression in an error's fields stays
  refused by name, as ESS's interpreter computes none there.
- A view field read through a reference is served (`story:view-related-fields`). A field declared
  `field: {related: {via: <reference>, field: <field>}}` answered `501`; a downstream consumer's
  specification has 26 such views. It now answers what the row the reference names holds now (a
  stored field, its identity or its `state`), from that entity's component, another one included,
  and is left out where the reference is empty or names no row, a removed one included, as ESS's
  interpreter answers. A read loads each referenced row once by its identity (`Store::load`),
  however many rows name it, and never scans the referenced entity. Such a view is read on the
  host's thread, since a store's reading handle answers no row by identity. A filter that reads
  through a reference is still refused.
- Released binaries carry their dependency list (`story:release-dependency-list`). A downstream
  consumer's image scan found no Rust crates in the 0.13.0 binary, so no dependency of Spindle was
  checked for a known vulnerability. The release workflow now builds the four binaries with
  `cargo auditable` 0.7.7, which embeds the crate list in a `.dep-v0` section that `trivy`, `grype`
  and `cargo audit bin` read; each build fails when the tool is missing or when `rust-audit-info`
  finds a runtime crate of `spindle-cli`, the workspace crates and `eventlog-postgres` included,
  missing from the list. Each release page also carries one CycloneDX 1.5 SBOM,
  `b10x-spindle-<version>.cdx.json`, made by `cargo-cyclonedx` 0.5.9 for the four targets and listed
  in `SHA256SUMS`. Each job that builds an archive or the SBOM hashes it, and the publish job
  checks every file against that hash before it writes `SHA256SUMS` from them, so a file changed
  between its build and the release page fails the release.
- `GET /api/events?after=<cursor>&limit=<n>` answers a range (`story:events-range-read`). A
  downstream consumer reported that `GET /api/events` ignored every query, so a proxy that polled
  it read and filtered the whole log on every poll. The answer is `{"events": [...], "next":
  "<cursor>"}`: at most `n` events after the cursor, in the order the whole list has them.
  `next` is opaque, and a cursor taken before a restart or a reset still resumes after its last
  event. `limit` is 100 by default and 1,000 at most, and a larger one is answered with 1,000.
  A malformed `after` or `limit` is refused `400`. Each store is read only after the position the
  cursor marks for it, so a poll with the cursor at the end reads no event, however long the log
  is. Without `after` or `limit` the answer is `{"events": [...]}` as before. The request log
  records a console request's query string as `query`, at most 2,048 bytes as the path is.
  Only the cursor of an answered read and a numeric limit are kept there, and every other name
  and value is written `…`.

### Changed

- `GET /api/events` answers the events each component's store committed, read through the
  store's reading handle beside the host's thread, instead of a list the host kept in memory: a
  served run no longer grows with every event it publishes, and with `store.durable` bound to
  `sqlite` or `postgres` the answer is the same after a restart. Every store reads back the events
  it committed after a position, each with the command its write was attributed to
  (`Store::events_after`, `Store::attribute`, the memory, SQLite, PostgreSQL and IndexedDB
  stores); the host attributes each command with a sequence and merges its components' events
  back into the order it published them. `Host::published` and `Reader::published` now read the
  stores and answer a `Result`. An event no write of a row carries (an outcome without a subject,
  one that preserves its subject, or a set outcome that selected no row) is committed to its
  store on its own, conditioned on the command's scans as a write group is
  (`Store::commit_events`), and listed as before. A reset of a store the host was given
  (PostgreSQL) records in the store that its events so far are forgotten
  (`Store::forget_events`), so a host opened on it later lists none of them; where that record
  cannot be written the reset fails as when the store cannot be emptied. An event an earlier
  release committed is listed with an empty `command`.
- eventlog moves from 0.9.2 to 0.9.3, whose PostgreSQL store answers a batch of reads with one
  statement per 1,000 reads and appends a group in batched statements: a scan of 50,000
  instances, or one write of 20,000, no longer takes one round trip per instance. One command's
  writes stay one transaction, locking each instance it writes: on PostgreSQL's default
  `max_locks_per_transaction` (64) and `max_connections` (100), a command writing more than about
  7,000 instances at once is refused with SQLSTATE 53200 and writes nothing, the message naming
  `max_locks_per_transaction`, which raised to 256 lands one of 20,000.
- Store format, in the SQLite store as in the PostgreSQL one: each write's `spindle.written`
  event names the instances it leaves, each at its stream's version after the write (event schema
  2, `{"rows": {stream: version}, "removed": {stream: version}}`), so a scan of the PostgreSQL
  store reads the entity's stream and one event per instance rather than the whole log. The
  SQLite store reads and scans a file of any earlier release as before, folding the whole file
  into its resting rows once when it opens (below), and adds writes in the new form. A PostgreSQL log holding writes
  that name no instances (0.10.0's, which name none, and those before 0.7.0, which record no
  entity version) is scanned whole when its stream `spindle:log` `unnamed-writes` exists, or
  when the entity's stream holds such a write.
- `GET /__spindle/metrics` writes a series only once something was counted in it
  (`story:metrics-observed-series`). Every command, failure kind, event, binding and entity series
  was written from the start: a downstream consumer's model of 471 commands scraped 15,565 series,
  261 of them non-zero, 1.5 MB per scrape. A served model of 500 commands that has run none now
  writes one series, `spindle_resets_total`; a counted series keeps its value and stays written.
  `spindle_entity_rows` is written from the first scrape that finds the entity holding a row.
  `spindle_http_request_duration_seconds` is now labelled by `method` and `route` template, so a
  slow route shows in its own series, and the new gauge `spindle_metrics_scrape_duration_seconds`
  reports how long the scrape before took.
- A request log record's `reason` never holds a value the caller sent
  (`story:refusal-reason-bounded`). One refused command with an 800 KB mistyped field grew
  `GET /__spindle/requests` by 804,364 bytes. Now every value in the refusal text is written `…`,
  the field and the type it expected kept, and the reason is at most 512 bytes. A map key, struct
  member or input field name the caller sent is written `…` too, and a record's `path` is at most
  2,048 bytes, cut with `…`: a ring of 10,000 records of 404s for paths near 64 KiB held about
  640 MiB. The answer the caller receives keeps an unknown field's name; the kernel now quotes a
  map key or struct member the caller sent (`"key"` where it wrote `` `key` `` or `[key]`), and the
  ingress text it could not percent-decode (`found "…"` where it wrote ``found `…` ``).

### Fixed

- The SQLite store builds on eventlog 0.9.4, which takes rusqlite 0.41 and libsqlite3-sys 0.39.1:
  libsqlite3-sys 0.38.2 bundled an SQLite with advisory RUSTSEC-2026-0459.
- A removal decided on a scan is conditioned on it as a change is: an outcome that `deletes:` its
  instance behind a `when_related:` guard over a row set, and a set outcome (`instances:`) behind
  one, is refused as a conflict and writes nothing where another writer wrote a row of the
  scanned entity between the scan and the write. `Removal` carries the scanned entities
  (`Removal::scanned`), which `remove` and `commit_all` check in the transaction that writes, on
  the memory, SQLite, PostgreSQL and IndexedDB stores alike.

- A set outcome (`instances:`) is conditioned on the scan that selected its rows: where another
  writer wrote a row of the entity between that scan and the write (a grant given while every
  grant of the person is revoked), the outcome is refused as a conflict and writes nothing,
  rather than landing and leaving the new row unselected.

- A second `run` on the same SQLite state is refused (`story:state-directory-lock`). Two runs
  given one `--state` each kept their own outbox and event list over one database. Now `run
  --state <path>` takes an exclusive advisory lock before it opens any store and holds it until it
  exits: on `spindle.lock` inside the directory where it serves HTTP, on `<file>.lock` beside the
  file where it reads stdin. A second run on the same state exits 1 before opening anything,
  naming the state and the id of the process that holds it. The operating system releases the
  lock with the process, after a SIGKILL too. Reading stdin, `run` names its lock file after the
  path the state resolves to, so a second run given a symbolic link to a held state file exits 1
  too. On Linux it also locks the database file itself, so a second run given a hard link exits 1
  as well; macOS takes no lock on the database file, where an `flock` excludes SQLite's own
  byte-range locks and SQLite would find its database locked.
- A served command checks its caller's grant before it reads the request
  (`story:command-grant-before-request`), as ESS's served application does. A fixed actor whose
  `may:` does not name the command, or a proven one, is refused `403` "not granted" naming that
  actor before the body, the query string or the path is read, so a malformed request from an
  ungranted caller no longer answers `400`. A granted caller's malformed request still answers
  `400`, and the transport limits (`411`, `413`, `408`) are still answered first. On a run whose
  requests prove their caller, a path variable is read only after the caller and its grant are
  checked, for a view too, so a request that proves no caller answers `403` whatever its path holds.
- A run serving HTTP without `--fixed-actor` or `--trusted-caller-header` refuses a read-granted
  view and a command some actor's `may:` names with ESS's standard refusal for a request
  authenticated as no caller, `403` `{"refused": "not granted", "actor": null}`
  (`story:unauthenticated-grant-refusals`). Such a view was read for anyone and such a command run
  as no actor. Nothing is read or written. A view and a command no actor's grant names are served
  as before. The grant is checked before anything else this ingress does not serve, so a granted
  command that reads its caller answers this `403` too, not a `501` naming the attributes it reads.
  The same holds wherever a model is served over HTTP with no caller: the Service Worker
  (`spindle-wasm`) and each deployed component process's ingress refuse every such view and
  command `403`. Neither takes `--fixed-actor` or a trusted-caller header, so neither can grant
  one; serve a model whose commands and views a caller must be granted with `b10x-spindle run`
  and `--fixed-actor` or `--trusted-caller-header` (behind a proxy that sets it).
- A view read on a SQLite state costs the rows of its entity, not the whole log
  (`story:view-read-without-log-scan`). Every `Store::scan` of a SQLite store read the tenant's
  whole feed and kept the events of the entity asked for, and 0.13.0 only moved that read beside
  the writer; a downstream consumer on 0.12.1 measured two filtered view reads over entities of
  tens of rows at about 480 ms each on a 142 MB state, while `GET /api/events` took 16 ms. The
  SQLite store now keeps each entity's rows as they rest, with their stream versions and the
  entity's version: folded from one read of its log when it opens, then from only the events
  appended since, read after each write it lands and before each scan or count, so a write by
  another handle on the same file is still seen. Scans and counts, on the store and on its reading
  handle, answer from them; the reading handle's connections share them, a read takes the rows of
  its entity as they stand at one position of the feed, and new events are folded in under a lock
  held only while they are applied, copying an entity only while a read still holds it. So a read
  still sees a write group whole or not at all, a group longer than one page of the feed included,
  and the reading pool's cap is unchanged. A reset or a restart opens a new store, which reads its
  log again. Memory holds the rows that rest, never the history: a log of 1,300 rows of 1 MiB,
  1,200 of them then written again small, holds 111 MiB once opened, scanned and counted; reading
  it in order holds, for a moment, the rows resting at each point of it (1.3 GiB here, as a scan
  of it did before). `SqliteStore::events_read` answers how many events of its log a store has
  read: the whole log once when it opens, then only what was appended. The fold relies on SQLite's
  single writer, under which no event lands behind a feed position already read; a PostgreSQL
  store keeps its scan by the entity's stream. Measured in a debug build on a machine at load 30 to 80, a state of 100,091 events
  whose read entity holds 40 rows: a view read took 1.51 s on the store and 1.31 s on its reading
  handle at the median of 5 before, and 0.45 ms and 0.34 ms after; opening it takes one read of the
  log (2.5 s), which the host already paid when it opened a store to count its rows. Every scan
  and count, on the store, its reading handle and a second handle on the file, equals a read of the
  whole feed after each step of drawn writes, refused groups, restarts and resets, on a new file and
  on one the 0.10.0 release binary wrote.
- `state move --from <dir>` takes the directory's lock (`spindle.lock`, the one `run --state`
  holds) before it reads a file, and holds it to its end. It read the files of a directory a
  running `run --state` was still writing; now, while a run holds the directory, it exits 1 naming
  the directory and the run's process id, before it connects to the database. The lock file a run
  leaves behind is no component's file and does not refuse a later move.
- A view with a field read through a reference (`related:`) is read beside the writer like every
  other view read (`story:view-related-fields`, `story:concurrent-reads`). Since related fields
  landed, such a view was answered on the host's thread, behind every command, because a reading
  handle could scan but not load a row by its identity; a downstream consumer reads 26 such views
  per request. A reading handle now gives a position of its store for some of its entities
  (`Reading::at`, `Position`), whose scans and loads answer the store as one write left it, so a
  read still sees a write group whole or not at all: the memory store takes the entities under one
  lock, SQLite takes them from its resting rows at one position of the feed, and PostgreSQL reads
  through the store's own pool, within `database_pool`, and holds only where no entity it read
  moved meanwhile, the view read again from a new position otherwise, up to 8 times.
- The `reason` of an unmet binding input in the request log (`unmet[].reason`,
  `spindle.observe.UnmetInput`) is bounded as a record's `reason` is
  (`story:refusal-reason-bounded`). It copied the host's text verbatim, so the value the event
  carried was logged (`"member-0042" is not a library.notices.ReaderRef`) and an 800 KB value grew
  one record by 800 KB. Every value in it is now written `…`, and it is at most 512 bytes, the
  binding, the input and the type kept.

## [0.13.0] - 2026-11-11

### Fixed

- A served `run` answers reads while a command runs (`story:concurrent-reads`). Every request was
  handed to the host's thread and answered one at a time, so a view read, the readiness probe
  `GET /api/model` and `GET /__spindle/metrics` waited behind any command, a slow external call
  included; a downstream consumer's probe got no answer during one slow request. Now commands, the
  reset, binding deliveries and ticks still run on the host's thread, one at a time in arrival
  order, and every read is answered beside it on a thread of its own: a view, `GET /api/model`,
  `GET /api/events`, `GET /__spindle/metrics` and `GET /__spindle/topology`
  (`GET /__spindle/requests` and `/__spindle/ui` were already answered by the listener). A view
  reads its store through the store's new reading handle (`Store::reading`): SQLite reads the file
  on connections of its own under its write-ahead log, at most one per processor (at least 2), at
  most 2 kept idle, all driven by one runtime; the memory store keeps each entity's rows as one
  value a write replaces, copying only an entity a read still holds. So a read sees the store as
  the last write that landed left it, never part of one, and neither waits for the other. The row
  counts a reader reads move a whole write group at once, and the events it lists are kept in
  chunks of 256, so a command never copies more than one chunk for a read. A reset hands readers
  the emptied stores, and their counts, only once its world is loaded. The trusted-caller proof and the read
  grants are checked on the read path as on the host's thread. A store with no reading handle, the
  browser's IndexedDB store, is still read on the host's thread. `spindle_host::Reader` reads a
  host from any thread, and `Listener::bind_reading` serves through one; the store contract gains
  a case every reading handle passes. `Clock` is now `Send + Sync`, and `Host::published` and
  `Host::emitted` answer owned values. Measured in debug builds on a machine at load 30 to 40, with
  a command held 2 s by its external call: a view read and `GET /api/model` took 2.0 s at the median
  before (each waited for the command) and 2.7 ms and 3.3 ms after on the memory store, 5.1 ms and
  5.4 ms on SQLite; `GET /__spindle/requests` took 0.9 ms before and 2.2 ms after. Two view reads
  of a store whose every scan takes 600 ms, sent together, answered the slower of the two in
  1.20 s at the median with every read on the host's thread, as before, and 602 ms after.

## [0.12.1] - 2026-11-11

### Fixed

- `GET /__spindle/metrics` no longer scans any store, and requests are no longer held behind it
  (`story:metrics-read-without-scan`). Since 0.10.0 every read counted `spindle_entity_rows` by
  scanning each entity's store, and a scan of a SQLite store reads its whole log, so one read
  cost the log once per entity, on the host's thread, while every request waited. A downstream
  consumer measured 42 s per read (504 commands, 125 entities, a few thousand rows) and its
  readiness probe timed out during each. The host now keeps each entity's rows: counted once when
  a store opens (one read of a SQLite store's log for all its entities, `Store::counts`), then
  moved by each write that lands, so the gauge answers what it did, a reset included, without a
  read. The kept counts see only the writes this process lands: one Spindle process writes a state
  directory, and a second writer on the same store (another process on the same SQLite files)
  moves rows the gauge shows only once the store is next opened. The gauge's `# HELP` line now
  says so ("kept from the writes this process lands and taken once from its store when the store
  opens"), the one line of the exposition whose bytes change. A family's series are found by an
  index instead of a search of every series, and each sample's labels are escaped once; every
  other byte of the exposition is as before. The regression test (500
  commands, 100 entities, 5,000 events on SQLite, a debug build on a heavily loaded machine)
  measured a read at 41.7 s to 56.3 s and a command sent during it at 53.4 s to 57.0 s before;
  after, five reads took 31 ms to 45 ms and the commands 40 ms to 73 ms. The read still runs on
  the host's thread, so a request that arrives during it waits for it, now for milliseconds.

## [0.12.0] - 2026-11-11

### Changed

- ESS 0.92.0: every ESS crate, `schema-contract` included, and CI's `ess` CLI move to tag 0.92.0; the
  specification requires ess 0.92 and the generated output is restamped. A specification in format
  `ess/34`, `ess/35` or `ess/36` is admitted, served over HTTP and conformed unchanged; before,
  `ess/36` was refused whole as `unsupported_format_version`. A format newer than `ess/36` is still
  refused whole, as ESS 0.92.0 refuses it.

## [0.11.0] - 2026-11-11

### Added

- `run` serving HTTP proves each request's caller with `--trusted-caller-header <name>`: a proxy
  in front of the ingress authenticates the request and sets that header to one JSON object,
  `{"actor": "<qualified actor>", "caller": {"<attribute>": <value>}}`, bound against the model as
  `--fixed-caller` is. The proxy is trusted by a shared secret: `--trusted-caller-secret <file>`
  is required with the header option (exit 1 without it, or for a file that cannot be read or is
  empty), and the proxy sends the secret on every request in the header `Spindle-Proxy-Secret`. A
  command that reads its caller then runs for that caller instead of answering `501`, and a
  read-granted view is read as it. A request for a command or view without the caller header,
  with it twice, with a value that names a member twice or proves no caller of the model, or
  without the right secret is refused `403` `{"refused": "not granted", "actor": null}` and writes
  nothing; no default caller is taken, and neither header's value nor the secret is ever printed.
  On such a run the console routes (`/api/*`) and `/__spindle/*` require the secret alone and are
  refused the same way without it. The ingress must be
  reachable only through that proxy, which must remove both headers from client requests. With
  `--fixed-actor` the run exits 1 (design § 11, `architecture-decision-record:http-caller-proof`).

- An event binding with a payload condition (`when: {event: X, where: …}`, ess/22) runs: the
  channel no longer refuses it at start ("a `where` condition is not supported by the channel").
  The condition is decided on each event's payload before the input is mapped, by ESS's own
  evaluator, as ESS 0.90.0's interpreter decides it: true invokes the command, false invokes
  nothing and reports nothing as failed, and a condition that reads an absent or `null` Optional
  field is unknown, invokes nothing and is reported as unmet binding input, with zero attempts,
  while the event's other bindings still run (`spindle_channel::Route::holds`,
  `MappingError::Undecided`).

## [0.10.0] - 2026-11-10

### Added

- An environment can bind an external cause to an HTTP call: `spindle-environment/1` takes
  optional `[http.<name>]` tables (`method`, `url`, `timeout_ms`, `secret_env`), and an
  `external.<command>.<outcome>` key of `provides` bound to `<name>` is answered by one request to
  that call each time `run` asks the cause, on stdin and served. The request is a
  `spindle-external/1` JSON body (capability, command, outcome, cause, the command's input); a
  `2xx` reply `{"holds": true | false}` answers it, and a timeout, a failure or any other reply
  fails the command `undecided` with nothing written (`501` when served). The secret is read from
  the environment variable `secret_env` names and sent as `Authorization: Bearer`; an unset
  variable exits 1 before the first request. `http://` only; a URL carrying userinfo and a
  `timeout_ms` outside 1 to 30000 are refused when the document is read, and a reply body is read
  up to 64 KiB. A call blocks the served run's one command thread until its reply or its timeout.
  A served run whose every external cause is bound to a call needs neither `--decisions` nor
  `--answer-default`. Under `--observe` a cause a call answers is listed and counted with the new
  `AnswerSource` `call` (`spindle.observe`), and one whose call failed as `unanswered`. A document
  without `[http]` reads as before.

- `run --observe` answers `GET /__spindle/topology` with a `spindle.observe.Topology`
  (`spindle-topology/1`), derived from the loaded specification: the ingress, the specification,
  its domains, their commands, views and events, each external cause and each binding, joined by
  `routes`, `contains`, `asks`, `emits`, `carries` and `invokes` edges. Every route has its
  `routes` edge, one answered `501` too. Each edge but `contains` carries live numbers read from
  the counters `GET /__spindle/metrics` exposes and the ring `GET /__spindle/requests` holds: a
  route's requests by status class and the sequences of its latest five, a cause's answers by
  source, the events a command appended, the envelopes a binding sent and the commands it invoked.
  Without `--observe` the route answers `404`. The panel at `GET /__spindle/ui` gains a topology
  screen that draws the graph top-down as SVG, the ingress first, and polls it.

- The kernel runs an `existing_instance:` outcome, which it refused before for every request of
  its command. Where the precedence plan places the branch, a creation whose identity the input
  names and a row already carries answers the branch's declared error and writes nothing;
  otherwise the creation takes the identity, as ESS 0.90.0's interpreter selects it. A command
  whose creations take their identities from different input fields beside `existing_instance:`
  stays refused by name: ESS reads such a command only after selecting the accepting branch.

### Fixed

- A command guard ordering a timestamp against `now` (`when: due_at < now`, `due_at < now -
  3600s`) is decided on the kernel's clock, in `when:`, `when_subject:` and a `when_related:`
  over one row, as ESS's interpreter decides it. The run reads its clock once, the same instant a
  row-set selector reads. Before, such a guard was `Unknown` and the command answered
  `Undecidable`. An invariant is still read with no current time, as ESS reads it at rest.

## [0.9.0] - 2026-11-10

### Added

- `ess/` specifies the reset and the world it loads, in a new domain `spindle.console`
  (`ess/domains/console.yaml`): `World` and `WorldRow` (the body of `POST /api/reset`: rows, a
  decision table and a mint seed, every member optional, no other read), `ResetAnswer`
  (`{"emptied": [...]}`, `200`) and `ResetRefusal` (`{"refused"}`, `400` before anything changed,
  `500` once a store could not be emptied or written). `AnswerSource`'s `world` names the world's
  `decisions`. No behaviour changes.
- `GET /api/deployment` answers `delivery` for each event binding: `guarantee`, ESS's
  `at_least_once` or `at_most_once` as the binding declares it, and `attempts`, the most times
  Spindle invokes its command for one event (5 where the binding retries a failure, 1 otherwise;
  `spindle.observe.BindingDelivery`). A periodic binding answers none.
- `run --observe` lists in each request's `unmet` every event binding whose input an event
  published while the request was answered did not fill, so its command was not invoked: the
  binding, the component that accepts the command, the command and why
  (`spindle.observe.UnmetInput`). `spindle.observe.RequestRecord` gains a required `unmet`, empty
  when every input was met. Before, such a binding was only a line on stderr.

### Changed

- `spindle.deployment` checks an admission decision itself. `DecideAdmission` takes `requires`
  beside `bindings` and `missing`, all three the admitter's answer, and `OfferBundle` no longer
  takes `requires`; an offer to an environment nobody declared is `unknown-environment`
  (`EnvironmentUnknown`). A decision inconsistent with its own `requires` is `not-decided` before
  the deployment's state is read, a binding the environment's `provides` does not list is
  `not-provided`, a refusal naming missing a capability `provides` lists is `missing-provided`,
  and a consistent refusal its external cause does not confirm is `unconfirmed`,
  each `AdmissionDecisionInvalid`. `Deployment`'s `requires`, `bindings` and `missing` are
  `Optional`, absent until a decision sets them; `DeploymentState` publishes them with `bundle`
  and `environment_id`, and `EnvironmentState` is new. Before, `requires` was the offer's caller's, `admitted`
  never read `provides`, and `refused` took a refusal naming a capability that was not required.
- Spindle's own specification types what an environment provides as the environment document
  states it: a new domain `spindle.environment` declares `Provision`, a capability or `prefix.*`
  key (`CapabilityKey`) with its implementations, most preferred first, and
  `spindle.deployment.Environment.provides` and `DeclareEnvironment`'s `provides` input are a list
  of them instead of `Binding`s. `DeclareEnvironment` refuses a key listed twice (`key-twice`) or
  one with no implementation (`no-implementation`) as `ProvidesInvalid`. That an exact key wins
  over a prefix, and the longest prefix over a shorter one, is stated on `provides`.
- `spindle.placement` names every refusal `spindle-target` returns: `RefusalCause` gains
  `EnvironmentMismatch`, recorded by `PlaceInstance`'s own `environment-mismatch` outcome, and
  `not-admitted` no longer covers an admission decided for another environment. An instance
  refused for several reasons records the first in `RefusalCause`'s order, the order
  `spindle_target::place` reports them in (`Refusal::cause` names each). `LaunchInstance`'s
  `not-admitted` is decided by the deployment's state instead of asked as an external cause,
  and `PlanInstance` refuses a deployment no one offered (`unknown-deployment`). Admitting
  `ess/` now needs `external.spindle.placement.PlaceInstance.environment-mismatch` and no
  longer `external.spindle.placement.LaunchInstance.not-admitted`.
- `task check:conformance` declares no known failure: `conformance-known-failures.json` is
  removed and the task passes neither `--known-failing` nor `--accounting-out`, so every executed
  scenario must pass. `spindle.placement.LaunchInstance/outcome/not-admitted`, the one scenario it
  declared, is no longer synthesised: ESS's synthesis refuses it (`ESS-SYNTH-001`). The outcome
  is covered by the authored scenario `spindle.placement/authored/launch-not-admitted`, which
  passes. `conformance.toml` holds 79 executed scenarios, 0 skipped and 0 known failed.
  `conform --known-failing` is unchanged.

### Fixed

- `spindle-kernel` asks no decider before a related row the request names and no store holds is
  answered, unless a branch it could select has a held-state answer for the addressed row, or a
  guard read past an external branch is unknown: an unknown deployment sent to `PlanInstance` is
  `unknown-deployment` whatever the decider would say of `not-admitted`. Before, the look-ahead
  asked `not-admitted` first, and a decider with no answer for it made the request `Undecided`.
- `conform` without `--suite`, and `spindle_conformance::synthesize`, run the authored scenarios
  the specification's `ess-inputs.yaml` lists under `scenarios:`, compiled by ESS
  (`ess_conformance::authored`) into the synthesised suite as `ess conform synthesize --scenarios`
  files them, and print a listed scenario ESS refuses, exiting 1. `spindle_spec::load` reads them
  (`Specification::scenarios`), refusing a missing or symlinked entry as `ess` does, and
  `synthesize` takes the `Specification`. Before, both synthesised without them: on `ess/`, 78
  scenarios where `task check:conformance` runs 79.

## [0.8.0] - 2026-11-08

### Added

- `run --observe` records what answered each external cause asked while a request is answered:
  the request's `externals` lists every one, in the order asked, whether the routed command or a
  command an event binding invoked on the way asked it, each with its `command`, `outcome`,
  `holds` (absent when nothing answered) and `source`: `world` (the decision table of the last
  reset), `file` (`--decisions`), `default` (the default branch `--answer-default` takes) or
  `unanswered` (the command answered `501`). `GET /__spindle/metrics` counts them as
  `spindle_external_causes_total{command,outcome,source}`, so every cause counted during a
  request is listed in it; a cause asked outside any request, by a command a timer fired, is
  counted and listed in no record. `spindle.observe.ExternalAnswer` gains a required `command`.
  Without `--observe` the decider is not wrapped. Before, `externals` was always empty and the
  family had no sample.

### Fixed

- `Surface::new` refuses two components that claim one route template of one method on one
  listener, under ESS's rule (ESS-HTTP-010: templates that differ only in their variable names),
  answering `SurfaceError::Collision` naming both. Before, `GET /things/{id}` and
  `GET /things/{key}` were both accepted and the second could never be reached.
- A creation branch takes an addressed row no store holds beside `unknown_instance:` on every
  command, as ESS's interpreter does (`addressed_unknown`), where it takes its identity from the
  input field that names the row: the creation may take the row, and the `unknown_instance:` answer
  applies only where the branch selected acts on the missing row. Where that branch acts on it
  without creating it, outside row sets, the missing row is answered before any present-related
  refusal (`selected_subject_refusal`). Before, outside row sets, the kernel answered every absent
  addressed row with `unknown_instance:` before any creation was read. A command that declares no
  `unknown_instance:`, a delete among them, answers an absent addressed row, whether or not it
  declares a creation, with its one declared not-found refusal (an `external:` refusal whose error
  carries the identity's type), before its `wrong_state:`, as the interpreter does; an error field
  that refusal gives no source is left out rather than minted. Before, it failed as undeclared or
  answered `wrong_state:`.

## [0.7.0] - 2026-11-08

### Added

- The kernel runs a set outcome (`instances:`): it selects every row of the named entity whose
  filter holds, read from the store as it was before the outcome, and moves, updates or removes
  each in ascending order of identity, as ESS's interpreter does. A move skips a row resting
  outside its `from` states, and zero rows selected is a successful outcome. `{count: changed}`
  reads how many rows changed, and an event declared once per changed row (`each: changed`, with
  its `when_state:`) is published once for each, its `{changed: …}` fields read from that row as
  it was before. A `{generated: true}` value is minted afresh for each row written and each event
  occurrence, as ESS's interpreter mints them. Every row and every event of the outcome is one
  store write (`Store::commit_all`): all of them, or, where one row is refused, none. A filter
  that walks the rows of an entity stays refused. Before, every such outcome was refused as
  unsupported.
- `Store::commit_all` writes several instances, with their events, atomically: the memory store
  and the IndexedDB store in one transaction, SQLite in one `eventlog` append group. A store that
  does not provide it checks every named version first and writes back what it already wrote
  where a later write is still refused. The store contract (`spindle_kernel::contract`) holds it.
- `run --observe` answers `GET /__spindle/metrics` with the run's metrics in the Prometheus text
  format (`text/plain; version=0.0.4`), exactly the families of
  `ess/fixtures/observe/metrics/families.json`, in its order: `spindle_http_requests_total` by
  method, route template, operation, kind, class and status class (an unrouted request has an
  empty route, operation and kind; a method RFC 9110 does not register is counted as `other`),
  `spindle_http_request_duration_seconds`, the counters the host holds per component read at
  scrape time (commands by outcome and failure, command durations, events appended, bindings,
  binding retries, timer ticks, store rows and bytes written), `spindle_entity_rows` read from
  each store, `spindle_resets_total`, and `spindle_external_causes_total`, declared with no sample
  yet. Duration buckets are `DURATION_BOUNDS_US` in seconds; a command's duration histogram has
  buckets, a `_sum` and a `_count` equal to its `+Inf` bucket; a duration histogram of
  `spindle-telemetry` now also keeps the sum of its observed microseconds
  (`HistogramValue::sum_us`, 0 in a frame from an older sender); `spindle.observe.Histogram`
  gains `sum_us`. The scrape is answered on the host's thread and
  is not recorded. `POST /api/reset` keeps every counter and the request log: only
  `spindle_entity_rows` falls and `spindle_resets_total` rises. `Host::rows` reads the rows each
  entity holds; `Exchange::metrics` names a scrape.

### Fixed

- A command whose outcome a `when_related:` guard over a row set selected no longer commits when
  another writer wrote a row of that set's entity between the kernel's scan and its commit: the
  commit is refused as a conflict (`StoreError::Conflict`, identity `*`), so a guard such as "at
  most one active reservation per reader and book" holds with two writers on one store. `Store::scan`
  now answers a `Scan`, the rows and the entity's version, and a `Change` carries the scanned
  entities it is conditioned on (`Change::scanned`), checked by `commit` and `commit_all` alike.
  The memory store counts the writes of each entity; SQLite appends one `spindle.written` event to
  a stream per entity in the same append group; the IndexedDB store counts the writes one global
  scope made or heard. A set outcome's writes are not conditioned on a scan yet.

- `adversary_links::a_second_hello_before_the_link_opens_is_refused` writes both `hello` frames in
  one `write_all`, so it always meets the pending link's refusal; it had written them in two
  writes, which a runner could split around an accept and so land on the open-link case that
  `a_second_hello_on_an_open_link_is_refused_naming_the_peer` asserts. No host code changes.
- A literal path segment wins over a path variable: of two routes of one method that both match a
  request path, the one with a literal where the other has a variable answers, as ESS's dispatch
  order (`ess_gen::http::dispatch_order`, `ESS-HTTP-011`) defines, whatever order the routes are
  declared in. Before, the first route in path-text order answered, so a literal that sorts after
  `{`, such as `/things/~modules`, was shadowed by `/things/{id}`. A request segment is compared
  with a literal of a route an `ess-http/1` binding declares after decoding percent-encoded
  unreserved characters (RFC 3986 §6.2.2.2), as ESS's served application compares it, so
  `/things/%7Emodules` reaches `/things/~modules`; a variable's value is decoded as before. A 405
  names each method once, sorted, in its body and in `Allow`; before, a method two matching routes
  share was named twice.

## [0.6.0] - 2026-11-07

### Added

- `run --observe` answers `GET /__spindle/ui` with the observe panel: one HTML page holding its
  script and style inline, with a one-line banner of the request totals and the request list
  (a "not served only" toggle), read from `./requests` beside it. Any page may frame it: no
  `X-Frame-Options`, no `frame-ancestors`; its `Content-Security-Policy` allows its inline script
  and style and `connect-src 'self'` only. `ui/vite.panel.config.ts` builds it into
  `ui/dist-panel/panel.html` (`pnpm build:panel`, run by `task ui` and `task check:ui`), and
  `b10x-spindle` embeds it; without it the route answers `503`.
- A refusing outcome an `ess-http/1` binding answers with an error object, `body: {<member>:
  error}`, is served: at the bound status, an object whose `<member>` is the error's wire name,
  beside the error's fields under their wire names, as `ess generate --kind openapi --http <file>`
  publishes it, and nothing is written. Before, such an outcome answered `501`.
- A view's filter that reads a field of its source is answered with the rows ESS's interpreter
  answers: a field compared with a literal of its type by `==` or `!=`, or by `<`, `<=`, `>` or
  `>=` where ESS orders the type (`archived == false`, `priority >= 3`, `kind != "draft"`), a
  timestamp also against `now` read once on the host's clock; a field listed `in:` or `none_of:`
  literals; `defined(<field>)`; and `exists` or `forall` over a list field of the row, its element
  compared with a literal, a parameter or an outer binder. A filter ESS leaves unknown for a row,
  such as `note == "keep"` over a row without a note, answers `501` as ESS's interpreter refuses
  the read. Any other leaf still refuses the filter whole, naming it. Before, such a view answered
  `501`.
- The kernel decides an outcome guarded by `when_related:` over a row set: every row of the
  selection's entity is a candidate, selected where the `where:` predicate holds of it (its fields,
  identity and held state, `input.`, `subject.` and the decision's `now`), and the `exists`,
  `count` or `forall` test is decided over the selected rows as ESS's interpreter decides it. On a
  command that creates its addressed row beside a row set, an absent row is left to the row sets
  and then the creation, as ESS does. A row committed by a second writer between the read and the
  commit is not yet detected. Before, such a command was refused as unsupported.

### Changed

- ESS 0.90.0: every ESS crate, `schema-contract` included, and CI's `ess` CLI move to tag 0.90.0; the
  specification requires ess 0.90 and the generated output is restamped.

### Fixed

- A refusal answered with the default envelope keys its `payload` by the error fields' wire names,
  as the bound OpenAPI document publishes it; before, a field renamed on the wire was written under
  its declared name.

## [0.5.0] - 2026-11-07

### Added

- A Service Worker serves a specification: `spindle-wasm` compiles it in the browser, admits it on
  a browser environment and answers its routes and the console routes (`GET /api/model`,
  `GET /api/events`, `POST /api/reset`) through the router the loopback listener calls, so the
  answers are the listener's and no request leaves the browser. A component whose state is bound
  to `indexeddb` keeps it in a `BrowserStore` of its own, every write landed before the answer;
  external outcomes are answered from a decisions file. `examples/environments/browser.toml` binds
  `ingress.network` to `service-worker` and `external.*` to `decisions-file`. `web/` is the static
  site, a Vue shell that registers the worker; `task web` builds it, and `task check` builds it
  and runs the Service Worker in a headless browser.
- `Host::supplied` opens a host on stores it is given, by component, for state bound to an
  implementation the host has no store of its own for; a reset removes every instance they hold.
  The decisions file is read by `spindle_host::Answers`, which `run` now uses too.
- `run --observe [--observe-requests <N>]` records every request its listener answers outside
  `/__spindle/`, `404`, `405` and `400` included, and answers `GET /__spindle/requests` with the
  totals per class and the last N records, newest first; `?class=` filters them. The reserved
  prefix is matched before any specification route, and a specification route whose first literal
  segment is `__spindle` is refused at start.
- The kernel evaluates sets, payload and error values read from the row an input field names, read
  once per command before the outcome. References stored on the subject, chains and lists stay
  refused by name.
- Several `BrowserStore` handles on one database, in one page or across tabs and workers: handles
  in one scope share one copy, every write re-reads its record inside its IndexedDB transaction
  and aborts on a mismatch, and landed writes reach handles in other scopes over a
  `BroadcastChannel`. Across real tabs a stale write is refused on the next flush or call, not on
  the write itself.

### Changed

- ESS 0.89.0: every ESS crate, `schema-contract` included, and CI's `ess` CLI move to tag 0.89.0.

### Fixed

- The link refusal tests wait for the refusals they assert, bounded by 10 s, instead of a fixed
  300 ms.

## [0.4.0] - 2026-11-07

### Added

- A view's `List<T>` parameter that the path does not carry is read from the query string as ESS
  publishes it: the key repeated once per element (`tags=a&tags=b`), each element read as `T`,
  required unless the parameter is `Optional`. `tags=a,b` is the one element `a,b`. An empty
  element, an element of the wrong type and a required list left out answer `400` naming the
  parameter. The host reads a filter that quantifies over a list parameter with `exists` or
  `forall`, its element compared by `==` or `!=` with the state, the identity or a field.
  Before, such a view answered `501`.
- A view's `Decimal` parameter, scalar or list element, is read from the query string as the
  number its decimal text spells (`amount=3.25`), so the view answers the rows ESS's interpreter
  answers; text that is not a decimal literal answers `400` naming the parameter. Before, every
  such read answered `400`.
- A command outcome an `ess-http/1` binding answers with `body: response`, `body:
  response.<field>` or `body: none` is served: at the bound status, the command's response bare
  as `application/json`, the value of the one field bare, or no body and no `Content-Type`, as
  `ess generate --kind openapi --http <file>` publishes it. Before, such an outcome answered `501`.
  An outcome bound with headers, a redirect, the `text` encoding or an error object still answers
  `501` when a request selects it, now naming which of those it is.
- `spindle.observe` specifies the request log (`RequestLog`, format `spindle-requests/1`), the
  metric families (`MetricFamilies`) and the topology (`Topology`, format `spindle-topology/1`) a
  served run will answer under `/__spindle/`, projected to JSON Schema, `spindle-observe-api` and
  the UI's TypeScript types, with fixtures checked against their schemas. No route serves them yet.

### Changed

- The command's response in an HTTP answer is written as ESS publishes it: each field under its
  wire name (`naming: {wire: …}`), through struct members, list items, map values, newtypes and a
  union's payload, and each enum variant in its wire spelling. That holds for the envelope's
  `response` and for a `body: response` or `body: response.<field>` answer alike. Before, the
  envelope's `response` keyed each field by its declared name.
- An outcome the runtime does not run refuses only the request that selects it. A command with
  one such outcome (a value it would generate of a type the runtime does not mint, an identity it
  cannot mint, a response field it does not choose, an error field nothing fills, a refusal that
  changes its row (`compensates: true`), secondary effects (`affects:`)) keeps its HTTP route and
  answers every other outcome as declared; the request that selects that outcome answers `501`
  naming the outcome and what it lacks, and nothing is minted or written. `run` reading stdin
  refuses it the same way, as an `unsupported` failure line. An outcome an `ess-http/1` binding
  answers other than with its status and the envelope is refused the same way. `admit`, `run`'s
  startup and `run` reading stdin name each such outcome on stderr. A construct selection reads
  (a condition, an outcome's shape) still refuses the whole command, and so does a command none of
  whose outcomes runs; `admit` and `run` reading stdin name such a command once on stderr as not
  served, as `run` over HTTP does. New: `spindle_kernel::selects`, `spindle_kernel::takes`,
  `spindle_kernel::execute_refusing`, `spindle_host::Host::submit_refusing`,
  `spindle_ingress::Route::refused`.

## [0.3.0] - 2026-11-06

### Added

- `spindle_ingress::route` answers a request value on a host with a response value, with no
  listener, socket or async runtime; the loopback listener answers through it. Without the default
  `listener` feature `spindle-ingress` builds for `wasm32-unknown-unknown`, and the wasm build
  check covers it.
- `spindle-store-browser`: a `Store` on the browser's IndexedDB, `store.durable` bound to
  `indexeddb` (`examples/environments/browser.toml`). It answers versions, conflicts and removed
  instances as the memory store does, writes each commit in one IndexedDB transaction, and its
  state is read back after the database is reopened. `task check` runs its tests in a headless
  browser. The host does not open it yet.
- `spindle_kernel::contract`: the cases every `Store` passes, run on the memory, SQLite and
  IndexedDB stores.
- `b10x-spindle` builds for macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`), and each
  release carries both archives in `SHA256SUMS`. The in-process commands run there as on Linux;
  `deploy`'s telemetry peer check reads `LOCAL_PEERPID`, and the longest telemetry socket path
  follows the platform's `sun_path` (103 bytes on macOS). The microVM launchers, vsock and the
  `/proc` resource readings answer `Unsupported` off Linux, and a process instance gets no
  parent-death signal there. CI checks and lints both macOS targets and runs the in-process test
  lanes on a macOS runner; a release publishes only once that job is green on the tagged commit.

### Fixed

- A SQLite conflict names the version the change named (none for a creation) and no held version
  for an instance never written, as the memory store does, instead of eventlog's stream positions.

### Changed

- Each crate's integration tests build into one test binary, `tests/<crate>/main.rs` with one
  module per former `tests/*.rs` file; test names are unchanged under their module path. Two
  tests that hold process-wide state keep their own binary: telemetry's allocation test and
  QEMU's context-id test.

## [0.2.0] - 2026-11-06

### Added

- Outcomes that `deletes:` their subject run: the memory store keeps the removed version, SQLite
  appends a `spindle.removed` event, and a later write to the removed instance is a conflict. A
  `DELETE` route runs a deleting outcome. Set deletions (`instances: where`) stay refused.
- Response fields of record, union, map, list, enum and constrained newtype type answer a value of
  that type; one rule decides the answer, the refusal and the derived capabilities.
- `--fixed-actor` may repeat: each command runs as the first fixed actor whose grant names it, a
  view is read as the first that may read it, and anything no fixed actor may run answers 403 and
  writes nothing. The n-th `--fixed-caller` pairs with the n-th `--fixed-actor`.

### Changed

- A refusal answers every error field it declares: a field with no source is read from the refused
  row, left absent when optional, minted from its type, or refused by name before the command
  runs. Capability derivation requires `identity.mint` or `clock` for such fields.
- A `wrong_state` refusal for an identity with no record answers no payload, as the published
  schema describes.
- A view the ingress cannot route (a `List` parameter in the query string, a body other than
  `rows`) answers 501 naming the construct and is listed at startup, instead of refusing startup.
- ESS moved to 0.88.0.

## [0.1.0] - 2026-11-06

The first release: `b10x-spindle` loads an ESS specification, derives the capabilities it needs,
admits it against an environment, and runs it in one process, as processes joined by TCP channels,
or deployed from a placement with a live observe API and UI.

### Added

- Served views take parameters from the path or the query string, typed and checked as ESS's
  served application reads them; a read-granted view checks its reader before reading the request.
- Commands accept `form`- and `query`-encoded requests as their HTTP binding declares.
- Guards over one related row (`when_related:`), including external branches in the look-ahead.
- `spindle-spec`, `spindle-kernel` and `spindle-host` build for `wasm32-unknown-unknown` with
  `--no-default-features`; a command runs there on the memory store. SQLite is the default-on
  `sqlite` feature.
- A release process: `release.yml` builds `b10x-spindle` for Linux (x86_64 and aarch64) on a
  pushed `X.Y.Z` tag and attaches `b10x-spindle-X.Y.Z-<target>.tar.gz` archives and `SHA256SUMS`
  to the bot-created GitHub release. macOS builds are not released yet: the host crates use
  Linux-only APIs (`accept4` and `SOCK_CLOEXEC` in `spindle-telemetry`, the parent-death signal in
  `spindle-target`).
- `b10x-spindle deploy`: place and launch every instance of a `spindle-placement/1` document as
  processes, and serve the read-only observe API and the observe UI built into the binary on
  127.0.0.1.
- `b10x-spindle run` serves a network-reached component over HTTP on 127.0.0.1: routes, command
  responses, read-granted views, a caller fixed at start and a world loaded per reset.
- `b10x-spindle conform`: run the conformance suite ESS synthesises from a specification against
  every component in one process, with known failures and counts held by `task check`.
- A documentation site, built with Docusaurus under `website/` and published at
  <https://beyond10x.github.io/spindle/>: overview, getting started, concepts, the rally example,
  the CLI reference and the status page; and a logo.
- `spindle-docs` generates the CLI reference from the clap definitions and the status page from a
  capability list whose shipped items each name the test that holds them; `task check` fails on
  drift.
- `b10x-spindle metrics`: the counters and histograms one component reports, derived from the
  specification (`spindle-telemetry`); `play` prints the table's non-zero counters under the grid.
- `b10x-spindle run --decisions <file>` and `--answer-default`: answer external outcomes without a
  per-line `external` object.
- List views with a `state ==` filter and `order_by`; minted `Uuid` identities through the derived
  `identity.mint` capability (bound to `uuid-v4` in both example environments).
- Host-side CPU and memory sampling per launched instance, and its share of the request.
- The `spindle.observe` domain with generated JSON Schema, Rust (`spindle-observe-api`) and
  TypeScript types, and the observe UI in `ui/` (Vue 3) built and tested on fixture answers.
- A specification directory is read through its `ess-inputs.yaml` when it has one. ESS moved to
  0.87.0.
- `b10x-spindle play`: the rally example's three components in one process, redrawn in the
  terminal after every tick until a side wins (`spindle-host`).
- `b10x-spindle run`: admit a specification, then execute commands read as JSON lines on stdin
  (`spindle-kernel`, with memory and SQLite stores).
- `spindle-timer`: periodic bindings on an injected clock, with the ESS periodic profile.
- `spindle-channel`: event bindings between components, in process or over TCP, with an outbox and
  at-least-once redelivery.
- `spindle-target`: the deployment target contract, placement within a target's ceiling, and the
  process launcher. `spindle.placement` in Spindle's own specification.
- `spindle-qemu` and `spindle-firecracker`: microVM launchers without root, as libraries; their
  tests run on a host with KVM (`task check:vm`).
- The rally example specification, `examples/rally/ess`.
- `b10x-spindle check`, `capabilities` and `admit`: load and compile a specification with
  `ess-compiler`, derive its capabilities, and admit it against a `spindle-environment/1`
  document (exit 3 when refused).

### Changed

- The `b10x-spindle` command-line definitions moved to `spindle_cli::cli` so the documentation
  generator reads the same clap definitions the binary parses. The commands are unchanged.
