# AGENTS.md — spindle

Spindle runs ESS specifications on the capabilities an environment provides: it loads and compiles
a specification with `ess-compiler`, derives the capabilities it needs, admits it against an
environment, and executes it. Humans start at [`README.md`](README.md); the design is
[`docs/design/spindle.md`](docs/design/spindle.md).

## Serves

- **O4 — products run on the foundation.** A compiled ESS model is the program; a product's
  specification runs without code generated per application.
- **O2 — decisions as data, with evidence.** Capabilities are derived from the specification, and
  admission records which implementation provides each one, or every one that is missing.
- **O1 — governed reach.** Each component of a system can run in its own isolation unit, with the
  technicals (storage, timers, channels, ingress) bound per environment.

## Map

| path | what |
|---|---|
| `.engineering/` | the AEP store (`aep.project/5`, protocol `adp/1`, profile `development.standard`) |
| `ess/` | Spindle's own specification: `spindle.deployment`, `spindle.environment` (what an environment provides: each capability or `prefix.*` key with its implementations, most preferred first), `spindle.placement`, `spindle.observe` (the observe API answers, and the request log, metric families and topology a served run answers under `/__spindle/`, `ConsolePages`, the observability console's sources and pages, and `Trace`, a request's spans, served at `GET /__spindle/traces/{trace_id}` by a run given `--observe-traces`), `spindle.console` (the reset a served run answers, `POST /api/reset`, and the world it loads); `ess/fixtures/observe/` holds API fixtures (`console/` written by `crates/spindle-cli/tests/spindle-cli/console_pages.rs` with `SPINDLE_RECORD=1`, which fails on a stale one; `traces/` a trace written by hand, held by `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs`), `ess/generated/` the generated JSON Schema (`task generate:observe`) |
| `crates/spindle-spec/` | `load`/`compile`: source files → `EssIr`, through `ess-domain` and `ess-compiler` only; `load` also reads the authored scenarios `ess-inputs.yaml` lists under `scenarios:` (`Specification::scenarios`), unparsed; `load_model` checks the same files and reads no scenario (`Model`: `check`, `capabilities` and `admit` load it); `load_with_implied_component` adds one component, `implied`, owning every domain, accepting every command and publishing every event, to a specification that declares none (`run --scenario` loads it) |
| `crates/spindle-capability/` | `derive` (IR → requirements with reasons), `Environment` (`spindle-environment/1`, TOML; `[http.<name>]` the HTTP calls an `external.` key may name, `http://` only to a loopback host, `ca_file` the PEM roots of an `https://` one; `[egress]` a published event to the call it is posted to, `Environment::egress_of`; `[observe]` with `otlp_traces`, the `POST` call a served run exports its traces to, `Environment::otlp_traces`; `loopback_host`), `admit` |
| `crates/spindle-kernel/` | executes commands against the compiled IR: guards, outcomes, entity and newtype invariants, events; SQLite, PostgreSQL (`postgres` feature: `PostgresStore`, isolated on loopback or hosted over verified TLS, `migrate`) or memory store, the SQLite and PostgreSQL stores one `LogStore` on an eventlog event store, each store with a reading handle other threads read it through beside its one writer (`Store::reading`, `Reading`; a scan and loads by identity from one position of it, `Reading::at`, `Position`; PostgreSQL's through the store's own pool); every store reads back the events it committed after a position, write by write up to a limit, each with the command its write was attributed to, and the position it is at without reading one (`Store::events_after`, `whole_writes`, `Store::events_head`, `Store::attribute`, `Committed`, `Origin`; events no row write carries are a write of their own, `Store::commit_events`, and a reset of a store emptied in place records that its events are forgotten, `Store::forget_events`; the log stores from their feed, the attribution in each write's `spindle.written` events); an egress cursor per call kept in the reserved stream `spindle:log` `egress:<call>` of the log, no published event (`Store::egress_position`, `Store::egress_posted`); a delivery cursor, the position up to which every `at_least_once` envelope a split component sent was acknowledged, in the reserved stream `spindle:log` `delivered`, the memory store's in memory (`Store::delivery_position`, `Store::delivered`, `contract::DELIVERY_CASES`); SQLite scans and counts from each entity's resting rows, folded from one read of its log when it opens and from the events appended since (`SqliteStore::events_read`); `StateSource`, `StateTarget` (both features): a SQLite file's feed appended into a PostgreSQL store group by group, versions kept; `contract`, the cases every `Store` passes; `private`: a state directory created `0700` and a state file `0600` on Unix, whatever the umask (`SqliteStore::open`, `run --state`'s lock files) |
| `crates/spindle-timer/` | fires periodic bindings on an injected clock; `Timer::pending_from` reads, for one binding, the instant from which a tick is pending |
| `crates/spindle-channel/` | carries event bindings between components (in-process, TCP); each envelope carries the instant its sender first sent it (`Envelope::sent_at_us`, the civil time `Sender::flush` is given, kept on a redelivery, absent from an older peer); each envelope staged keeps the civil time `Sender::publish` is given until it is sent (`Sender::oldest_staged`), and `Sender::unacknowledged_by_binding` counts the unacknowledged ones per `at_least_once` binding; `Sender::restage` stages an event read back from the log again for its `at_least_once` bindings only, none for one the component does not publish |
| `crates/spindle-target/` | the deployment target contract: `Launcher`, `LaunchPlan`, `Running`, `Exit`, `place`/`start`; the process launcher (`with_telemetry`: `SPINDLE_TELEMETRY=unix:<socket>`, and `SPINDLE_TELEMETRY_READS=queues`, the optional frame fields its collector reads, which `launch_variables` sets wherever it sets the endpoint; each instance in its own process group, sent SIGTERM by `PR_SET_PDEATHSIG` when the launching thread ends, on Linux only; `hand`: listeners already bound, inherited by the instance on descriptors 3 and 4, `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD`, taken back by `inherited_listener`; `ENV_INGRESS_OF_PREFIX`, `SPINDLE_INGRESS_OF_<COMPONENT>`, the ingress `run --front` forwards a component's requests to); `console`: a guest's serial console without the guest kernel's records, each kept run mapped back to the console as written (`without_kernel_records`, `Cleaned::raw_offset`), read by both microVM launchers |
| `crates/spindle-qemu/` | `QemuLauncher`: QEMU `microvm` with the host kernel, a Rust `/init` in a cpio initramfs, a private user and network namespace; `with_telemetry`: a `vhost-vsock-device` per guest; Linux only: elsewhere every spawn answers `Unsupported` and `spindle-qemu-init` exits 2 |
| `crates/spindle-firecracker/` | Firecracker launcher: API socket, taps on a bridge inside a private user and network namespace; `with_telemetry`: a vsock device, `vsock.sock_<port>`; Linux only: elsewhere every spawn answers `Unsupported` and `spindle-guest-init` exits 2 |
| `crates/spindle-telemetry/` | the `Telemetry` port: atomic counters and fixed-bucket histograms per instance, `CountingStore`, the counter catalogue derived from the IR (each view of an owned entity: its answered and refused reads, rows returned and read histogram, recorded by the host through `Sink::viewed`; each event binding whose command it accepts, its delivery histogram, and each periodic one, its tick lag, recorded by the host through `Sink::delivery` and `Sink::tick_lag`); the transport: `Sender` (one `spindle-telemetry/1` frame per period to `SPINDLE_TELEMETRY`, `unix:` or `vsock:`), `Frame` (its optional `queues`, a `QueueReading` of what waits in the instance, filled only where `SPINDLE_TELEMETRY_READS` names `queues` and the instance gave a source, `SenderOptions::with_queues`; a word the instance does not know is ignored, so an older collector, which `deny_unknown_fields` would make close the connection, is never sent it), `FrameReader`, `spans` (the span collector: a thread armed for one request, `spans::arm` and `spans::take`, collects the host's command and binding spans and each store and view sample and external answer under the innermost span open, a parent of another arming opening nothing, at most `SPANS_MOST` spans, the rest counted; an unarmed thread reads one thread-local flag and allocates nothing), `vsock` (Linux; elsewhere `vsock_refused.rs`: the same types, every connect and bind `Unsupported`; `read_resources` reads `/proc` and is `Unsupported` off Linux too) |
| `crates/spindle-host/` | every component of a system in one process: per-component admission and store, the timer on an injected clock, in-process channels, one-row and list view reads, each counted on the component that owns its source (`Host::view_uncounted` the runtime's own read, counted nowhere), a view whose source or referenced entity a component the host does not run owns refused by name before any row is read (`spindle_host::reads_reaching`, the same check for a surface given a reached set; `story:cross-component-view-refused`), a paged view read as one page with its total (`Host::listed_with`, `Reader::listed_with`, `Listed`), the same reads from any thread beside the host's (`Host::reader`, `Reader`: views through each store's reading handle, events, rows, counters), the events published read from the components' stores, each command attributed with a sequence they merge back by (`Host::published`; the host keeps no list of them), a run seed every identity is minted from, again after a reset whose world has no mint (`Host::seeded`), an injected decider for `external:` causes (`Host::deciding`; `Host::admitted` on a shared model and an admission made once), a row written as it rests into its owning component's store (`Host::establish`), the identities of every row of an entity its owner's store holds (`Host::identities`), what waits, a snapshot of each component's outbox, unacknowledged envelopes and pending ticks it publishes after each publish and flush, settle, advance, start and stop and at each poll of a call waiting on its peers, only while a reader holds it and only where what waits changed (`queues`, `Queues`, `Reader::queues`, `Reader::without_queues`, `Host::queue_snapshots`), and a telemetry frame's reading of it on the reader's clock, each entry listed from the first reading that finds it above 0 (`QueueListing`, `queue_source`); one component of a split run on stores it is given (`Host::component_supplied`), its own admission timed (`Reader::admission_durations`, one entry), which, once asked to replay (`Host::replay_unsent`), stages the events committed after its store's delivery cursor again for its `at_least_once` bindings, waits until they settle and saves the cursor after each call that published and settled with nothing staged or unacknowledged, a store with no cursor yet saving its head; on a thread that collects spans (`spindle_telemetry::spans`), a command span around each call of the kernel and a binding span per envelope delivered in the process, under the span of the command that staged it (`staged_by`); `rally::frame` |
| `crates/spindle-store-browser/` | `BrowserStore` (wasm32 only): the `Store` on IndexedDB, `store.durable` bound to `indexeddb`; reads from memory, each write one IndexedDB transaction, `flush` waits for them; its tests run in headless Firefox or Chrome (`task check:the_browser_store_keeps_state_in_indexeddb`, a WebDriver on `PATH`) |
| `crates/spindle-wasm/` | `Spindle` (wasm32 only), the wasm-bindgen entry a Service Worker opens from a JSON `Config`: the opening of `spindle-embed`, the specification compiled in the browser, admitted on its environment (`ingress.network` bound to `service-worker`, `external.*` answered from the decisions file through `spindle_host::Answers`), one `BrowserStore` per component bound to `indexeddb` (`Host::supplied`), every request routed by `spindle_ingress::route` with the console routes, writes flushed before each answer; its tests run inside a Service Worker of a headless browser (`task check:a_service_worker_serves_a_specification`) against exchanges the loopback listener answers natively |
| `crates/spindle-embed/` | a host opened in-process from texts (`admit`, then `Admitted::open`: compile, admit, decisions and the answer default, the `ess-http/1` binding, the surface with the console routes, `Host::supplied` on the caller's stores) and answered one request at a time (`Opened::answer`, `spindle_ingress::route_with`, a reset's world read by `spindle_host::read_world` where the opening allows it), and `answered`, the headers and body a transport writes (null-body statuses without a body); no file, socket, thread or std clock, so it builds native and wasm32; the Service Worker host and the Node export call it |
| `crates/spindle-node/` | `Spindle` (wasm32 only), the Node export: bound by `wasm-bindgen --target web` into an ES module whose glue imports nothing, loaded by Node 22 from bytes; `create` (a JSON `Config`: sources, environment with every store bound to `memory` and `ingress.network` to `node`, decisions, `answerDefault`, binding, `fixedActors` as `run --fixed-actor`/`--fixed-caller` takes them, checked by `spindle_embed::fixed` with `run`'s `Caller::fixed`), `notServed` (`Surface::report`, the lines `run` prints before listening), `handle` (plain objects in and out, one request at a time), `reset(world)`, `dispose`; its tests run under `node --test` (`tests/node/*.test.mjs`, `task check:node_serves_a_specification`, the module from `SPINDLE_NODE_MODULE` or `target/spindle-node`) against exchanges the loopback listener answers natively (`tests/spindle-node/listener.rs`, `tests/spindle-node/fixed_actor.rs`, `tests/fixtures/`) |
| `crates/spindle-conformance/` | `HostTarget`, the in-process `ess-conformance` target (`HostTarget::clocked`: every host on a given clock and mint seed; the model and its admission made once and shared by the host of every scenario, each with fresh stores; `external:` causes answered as a scenario forces them, and one it does not force from a decisions file where the target is given one (`HostTarget::answering`, which `run --scenario --decisions` passes), `establish` steps written through `Host::establish` after ESS checks them; a step the system takes itself (a command every grant of which is a `system: true` actor) taken where a scenario awaits it, issued as that actor with the inputs its system decides tried in ESS's interpreter's order, the first that takes an accepting branch committed; what each command of the scenario answered, `HostTarget::answered`, which `run --scenario` prints on each act's line); `synthesize` (ESS's synthesis with the listed authored scenarios compiled in by `ess_conformance::authored`, the suite `ess conform synthesize --scenarios` writes), `prepare` (that suite, or a supplied one admitted without synthesising, its listed scenarios still checked by `ess_conformance::authored`), `execute`, `Run` (`account`: ESS's known-failure accounting, bound to `build()`), `Counts` (`spindle-conformance-counts/1`) |
| `crates/spindle-ingress/` | the HTTP adapter behind `ingress.network` (`http-loopback`): routes and answers as ESS publishes them (derived, or from an `ess-http/1` binding compiled by ESS), and the console routes (`console.rs`; `GET /api/served`: every route, served or not, each not served with the reason the start log prints, `Route::not_served`; on a surface made `Surface::reaching`, a view that reads an entity owned by a component neither reached nor the route's own is `Unserved::Host` with the host's refusal); hyper on 127.0.0.1 (`bind_reading_on`: the IP address given, which `run --address` passes; off loopback, `exposed`, only a surface made `proving_callers`, served `requiring_secret`: every request without the proxy secret but the live and ready probes and their aliases `/livez` and `/readyz` (`surface::health`) 403 before anything is read, or one made `verifying_tokens` over TLS; `Surface::verifying_tokens` takes a `CallerToken`, which checks each request's bearer token and maps it to a caller, every request without a valid one but the live, ready and seed probes answered 401 and neither recorded nor counted; `Surface::limited` takes `Limits`, which `run --max-connections`, `--max-head-bytes` and `--request-timeout` set: at most 512 connections, the rest left in the kernel's backlog, a head over 64 KiB or 100 headers answered 431 by hyper, a connection silent for the head read time, 10 s, pausing that long in its body or taking over the body read time for it in all, 10 s (`Limits::body_read`; 408), or whose answer makes no write progress for that long (`Stalling`, below TLS), closed, each request's deadline kept in its `Exchange` so `next` never hands one past it, connections in the backlog at `close` taken and answered, and every request answered within 30 s of its body read, 503 `committed: false` while queued, then never handed, 504 once taken), commands and the reset handed to the host's thread (`Listener::bind_on`: every request handed over, no reader, for a front without a host; `Exchange::path`, `Exchange::answered_as`, the caller a request is answered as or the served run's refusal, `Exchange::reply`, a `Response` written as given; `Listener::close`: each request still queued answered `503` and every answer handed back written before the server thread ends; dropping the listener writes none; `Listener::stopping`, a flag a signal handler sets, after which `GET /__spindle/ready` and `/readyz` answer 503 and each request arriving outside `/__spindle/` but `/livez` and `/readyz` 503 at once; `GET /__spindle/live` 200 while the caller holds a request `Listener::next` handed it or called `next` within `LIVENESS`, 60 s, or `Listener::live_within`), and with `bind_reading` every read (a view, `GET /api/model`, `GET /api/events`, `GET /api/served`, metrics, topology) answered through the host's `Reader` on a blocking thread of its own; `bind_guarded` also refuses a foreign `Host` (403) and a request without its token (401); `Surface::observing` records each answered request for `GET /__spindle/requests` (`observe.rs`; its path kept as the route template, of an unrouted request the first segment) and answers `GET /__spindle/metrics` in the Prometheus text format through the host's reader (`observe/metrics.rs`: requests, the host's counters, entity rows, what waits from the host's queue snapshot (`Reader::queues`, each series written from the first scrape that finds it non-zero), resets, external causes by what answered each and how long each answer took, as `run`'s decider notes them on the `Recorder` (`Recorder::answered_in`), and a seed's counts, as `run` notes them there (`Recorder::seeded`); a request's record lists every cause asked while it was answered, each with the command that asked, and none asked outside a request is kept; a record also lists every event binding whose input was unmet on the way, `unmet`, and every command a binding invoked on the way that was refused, `refused_bound`, each with the command whose event the binding carried, counted as `spindle_bound_refusals_total`), `GET /__spindle/metrics/families` with the families it writes, in its order, a `spindle.observe.MetricFamilies` read from no store, and `GET /__spindle/topology` through it too (`observe/topology.rs`: the graph derived from the IR and the surface's routes, each edge but `contains` with live numbers from the recorder and the host's counters; on a host that runs part of the specification, the domains of the components it does not place left out with their nodes, a binding kept where its event or its command is, and every edge to a node left out dropped), `Surface::tracing` keeps the span tree of each request it records, named by the record's `trace_id` and answered at `GET /__spindle/traces/{trace_id}` while the record is in the ring, the thread answering the request armed in `Pending::serve` and `Pending::read` (`observe/traces.rs`: ids from version 4 UUIDs under the `listener` feature, times from the head read), and `Surface::exporting_traces` hands each trace, the value the ring shares, to a queue as long as the ring with `try_send` once the ring's lock is released, a trace that finds it full dropped, `TraceExports` its receiving end (`batch`, `counted`), and `spindle_trace_exports_total{exported}` the traces sent, failed and dropped (`story:otlp-trace-export`), `Surface::with_panel` answers `GET /__spindle/ui` with the page it is given (503 without one), `Surface::with_seed` answers `GET /__spindle/seed` (`health.rs`: the `SeedState` a run's seed publishes, `none`, `running` or `ended` with its counts) and `GET /__spindle/ready` (200 once the seed ended, 503 before), with or without a recorder and without the host's thread, and `/__spindle/` and the aliases `/livez` and `/readyz` (`Reserved::of`) are reserved |
| `crates/spindle-control/` | the control process `deploy` runs: a `spindle-placement/1` document placed and launched (process targets), telemetry collected over a Unix socket, the last 15 minutes of samples kept, the read-only observe API, the samples as Prometheus text at `/__spindle/metrics` and `/__spindle/metrics/families` (each instance's last frame by sequence, kept past the window, every series labelled `placement`; the queue gauges of each running instance from its frame's `queues`, a binding written only where `spindle_ingress::reportable_queues` lets its component report it, none for an instance that no longer runs, and `GET /api/stream` without `queues`) and the UI on 127.0.0.1 (token, `Host` check; each network component's ingress gets `ingress` and `ingress_token` settings and is guarded the same way; each instance's link and ingress address bound by the control process and its listener held until it is handed to the instance at launch, closed for one not run; a telemetry frame counts only from a peer in the instance's process group; `src/collect.rs` bounds what one connection can make it hold: a line over `FRAME_LIMIT`, five periods without a frame, readers over one per instance and eight, a full queue to the supervisor, its drops counted by `Control::dropped_frames`); `build.rs` embeds `ui/dist`, and without it `GET /` answers 503; `spindle-control-fixture` is its tests' instance |
| `crates/spindle-cli/` | `b10x-spindle`: `check`, `capabilities`, `admit`, `run` (JSON lines on stdin, `--scenario` replaying an `ess-scenario` document through `ess-conformance`, or HTTP where `ingress.network` is required, `--http` an `ess-http/1` binding, `--seed` a JSON array of commands submitted at every start beside the listener, `seed.rs`, a seed entry the host or kernel rejects stopping the run with exit 1, on a `--state` applied once: `seed.json` there (`0600`) records the seed file's digest, the entries done and those rejected, a restart re-sending the rejected ones and resuming after the rest and one with another file refused unless the state holds no row; on PostgreSQL with `database_lease` the same record is the row `seed` of the first component's `<prefix>_p_lease`, read and written by the lease thread (`database::SeedRow`, `spindle_kernel::Lease::record_seed`) whatever token the run leads at, looked for in every current component's lease table and, where none holds one, in the lease tables of removed components found by table name (`Lease::orphan_tables`), a store with rows and no record taken as seeded; `Seeding` publishes the seed run's state, which `GET /__spindle/seed` and `GET /__spindle/ready` answer, `ended` only once the last entry's submission returned; a signal sets the listener's stopping flag itself (`stopping_on`) and the loop then answers the exchanges already queued for up to `--drain` seconds, 20 by default; then, as once a rejecting seed ends, the loop stops taking exchanges and closes the listener (`Listener::close`) before the exit; `--clock` a manual clock at an RFC 3339 instant, which a stdin line's `at` moves forward; `--mint-seed` a seeded mint, the run's seed held by `Host::seeded`; `--console on`/`off` (`SPINDLE_SETTING_CONSOLE`) serves the console routes or skips `Surface::with_console`, decided by `cli::console_served`, off by default where `--address` is off loopback; a stdin line whose result is a failure makes the run exit 1 after the last line; reading stdin it fires the event bindings through `spindle_channel::Router` on its one store, each bound command printed on its own line with `caused_by`; a stdin line `{"arrange": [rows]}` writes rows read by `spindle_host::read_world`, and `{"$line": n, "pointer": ...}` in a command's input names a value of an earlier line's answer, `src/lines.rs`; `--observe-traces` beside `--observe` keeps a span tree per recorded request (`Surface::tracing`, `story:request-span-tree`), refused with `--component`, `--stdin`, `--front` and `--scenario`; `--log-format json` every stderr line of a served run one JSON object, `src/log.rs`, set once in `main`; `--component`: one component of any specification on the set-up `play --component` uses, `src/component.rs`, with `--state <dir>` (`store.durable` bound to `sqlite`, `<dir>/<component>.sqlite`, the directory locked) or its PostgreSQL tables (`database::component_stores`, `database_lease` refused) its state kept and its unacknowledged `at_least_once` events replayed once every link is up (`Host::replay_unsent`), `--state` on any other binding exiting 1 before it listens, its ingress answered once every link is up and the replay settled, its periodic bindings started then, its external causes answered as a served run answers them, by the answering set-up the served run uses (`answering` in `main.rs`) over the component's own bindings, the decider handed to `Host::component_deciding`, its ingress proving each request's caller in `--trusted-caller-header` beside `--trusted-caller-secret` where they are given, `component::Trusting`, its surface reaching the component alone and one `not served` line printed before it listens for each view that reads another component's entity, which its host refuses `501` by name (`admit --component` prints the same, and `--front`, reaching each route's own component, prints them and lists them in `GET /api/served`), `--observe` (with `--observe-requests` and `--observe-series`) answering the reserved routes for its own component on its ingress, or for a component reached in process only on `--observe-listen`, a guarded loopback listener of a surface of no component, the one surface built in `component::admit` before the host opens and its recorder handed to the decider (`story:component-process-observe`); `play --component` refuses every external cause); `--front`: no component, the routes of every component reached over the network served and each request forwarded on a thread of its own to `SPINDLE_INGRESS_OF_<COMPONENT>` with the token of `ingress_token`, the caller proven and the grant checked first and sent on in `Spindle-Caller` beside the secret of `--front-secret`, `GET /api/model` and `GET /api/served` answered there and every other console route `501`, `src/front.rs`; a served run on the system clock and `run --component` fire the periodic bindings they host on the wall clock, each host context field read from the setting `host_context_<field>`, a binding whose field is not given named on stderr and not started, one tick driver for them and `play --component`, `src/ticks.rs`, `metrics`, `play` (`--component`: one component, serving its ingress at `SPINDLE_SETTING_INGRESS` when given, its link listener and ingress taken from `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD` when handed over), `deploy` (the control process, `spindle-control`), `conform` (a suite synthesised from or written for a specification, run against `HostTarget`, `--counts` held, `--known-failing` an `ess-known-failures/1` declaration), `store migrate` (the tables of every component bound to `postgres`, `src/database.rs`, which also opens their stores for `run` from the `database_*` settings), `state move` (a `run --state` directory's streams moved into those tables, versions kept, `src/state.rs`) (exit 3 = refused), `toolchain install|list|which` (a released `b10x-spindle` for the target `build.rs` records as `SPINDLE_TARGET`, the version given or pinned by the nearest `spindle-toolchain.toml`, fetched from `SPINDLE_TOOLCHAIN_BASE_URL` (`https://` through the hyper and rustls client of `src/calls.rs`, `file://` or a directory), checked against `SHA256SUMS` and, from 0.29.0, with the external `cosign verify-blob`, extracted with `flate2` and `tar` and cached; exit 2 = cached without a signature; `src/toolchain.rs`, its tests on a recorded release directory and a stub `cosign`); an external cause the environment binds to an `[http.<name>]` call is answered by one `spindle-external/1` request to it (`src/calls.rs`, hyper; `https://` over rustls on `ring`, verified against the platform's roots, `rustls-native-certs`, or the call's `ca_file`; never in `spindle-host` or `spindle-capability`, which the browser worker compiles); a served run posts each event the `[egress]` table binds to its call, one `spindle-egress/2` body per event, at least once and in commit order per component, from a lane thread per component and call that reads a second handle on the component's store, the cursor saved on the run's thread (`src/egress.rs`); a served `run --observe --observe-traces` exports each trace to the call `[observe] otlp_traces` names as OTLP/HTTP with JSON, mapped by hand with `serde_json`, from the thread `spindle-otlp`, up to 64 traces per post through `Call::post`, a failed post dropping its batch and the next waiting a doubling pause, halted at step 2 of the run's end order (`src/otlp.rs`, its example `tests/fixtures/otlp/rally-open-match.json` written again with `SPINDLE_RECORD=1`); `run --caller-token` verifies each request's bearer JWT against the issuer's JWKS, fetched before listening and refreshed on a thread of its own, and maps its claims to a caller (`src/token.rs`, `jsonwebtoken` on `ring`); `run` reads the `CLOUDSPEC_ESS_*` variables of a cloudspec-generated Kubernetes deployment, the four that map to a flag through clap `env`, the proxy's secret (`CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN`), the retired single header and the line naming the rest in `src/cloudspec.rs`, the header the secret arrives in `--trusted-caller-secret-header` (`Surface::secret_header`); the clap definitions are `spindle_cli::cli`; `build.rs` embeds `ui/dist-panel/panel.html`, the panel `run --observe` answers at `GET /__spindle/ui` |
| `crates/spindle-observe-api/` | generated Rust types of the observe API; outside the workspace, drift-checked by `task check` |
| `crates/spindle-kpi-api/` | generated Rust types of the key-figure documents of `spindle.kpi` (`KpiCatalogue`, `KpiBaseline`, `Measurement`; `KPI_ROOTS` in `Taskfile.yml`); outside the workspace, drift-checked by `task check` |
| `crates/spindle-kpi/` | `spindle-kpi`, the one writer and judge of key-figure measurements (a library and a binary on `spindle-kpi-api`, `serde_json`, `clap` and `anyhow`, run from the workspace root): `record <id> <value>` (`--from-file`, `--bytes-of`; `spindle_kpi::record` for a Rust test) writes `target/kpi/measured/<id>.json` with the commit `HEAD` and `GITHUB_RUN_ID`, through a temporary file and a rename, an id no lane enum holds refused (exit 2); no file outside the crate writes under `target/kpi/measured/` (`writers::no_measurement_is_written_outside_spindle_kpi`); `check` (`task check:kpi`, `JOB` default `gate`, `LANES` default `runtime,test,build`, the compared revision `KPI_AGAINST`, which `ci.yml` sets to `HEAD^1`, else `main`, else `origin/main`) holds each lane's enum `spindle.kpi_<lane>.Figure`, catalogue `ess/kpi/<lane>.json` and baseline `kpi/baseline/<lane>.json` (a lane without one not held, unless the compared revision holds it: then each of its figures is `baseline-worse-without-decision`) and exits 1 on `worse`, `improved-not-taken`, `missing`, `baseline-worse-without-decision`, `stale` and `unmatched` (a worse value, a wider tolerance, a flipped `better` or an exact figure made sampled needs an `authorized_by` the compared entry does not carry already), a sampled figure compared only where `GITHUB_ACTIONS=true`; `task check` removes `target/kpi/measured/` first and runs `check:kpi` last; `task kpi:take` writes measured exact values into the baseline (a worse one with `AUTHORIZED_BY=<id>`), `task kpi:seed FIGURE=<id> RUNS=<file>` a sampled figure's median, spread and band from at least 20 runs (fewer refused), the band `ceil(150 * max(max - median, median - min) / median)` percent, one and a half times the seed's largest deviation, so the next run of the same runners lies inside it; `task kpi:reband FIGURE=<id>` sets that band again from the committed spread, a wider one only with `AUTHORIZED_BY=<id>`, written into the entry's `authorized_by` (seed and reband refuse an id the entry already carries, which check reads as no decision); take and seed take `MEASURED` and `COMMIT` for a CI run's downloaded measurements; check and take refuse (exit 2) a measurement directory that does not exist or holds no measurement of a figure of their lanes and job, decided after every document is read (a lane the call does not hold, or that holds no figure of the job, refuses nothing), and take ends with `kpi: take: <dir>: <n> figures of lanes <lanes> measured, <w> taken into the baseline`; a directory downloaded for a run on a build node sits in the tree, outside `target/` and outside every path `.gitignore` names (for example `kpi-measured/` at the root, removed after the take), because the build node receives neither (`story:kpi-take-refuses-an-empty-measurement`); a `worse` of a sampled figure on CI is answered by its band or its measure (a fresh seed, a reband, a change of what is timed), not by a re-run of the job (`story:kpi-sampled-band-holds-runner-spread`) |
| `crates/spindle-docs/` | generates `website/docs/reference/cli.md`, `website/docs/status.md` and `website/data/status.json`; binds a built site to its commit (`provenance`) |
| `ui/` | the observe UI: Vue 3 + TypeScript, Vite, pnpm; `ui/src/api/generated/` is generated; `task ui` builds `ui/dist`, which `b10x-spindle` embeds, so `task build` and `task check` build it before cargo; `src/panel/` is the observe panel, built by `vite.panel.config.ts` (its plugin `dev/inline.ts` inlines script and style) into `ui/dist-panel/panel.html` |
| `web/` | the Service Worker site: Vue 3 + TypeScript, Vite, pnpm; `src/sw.ts` opens `spindle-wasm` with the `spindle.json` the build emits (`SPINDLE_SPECIFICATION`, `SPINDLE_ENVIRONMENT`, `SPINDLE_DECISIONS`, `SPINDLE_BINDING`), `src/wasm/` is generated by `wasm-bindgen`; `task web` builds `web/dist`, and `task check` builds it (`check:the_static_bundle_builds`) |
| `website/` | the documentation site, Docusaurus pinned to `@beyond10x/docs-system`; logo in `website/static/img/`; offline search `@easyops-cn/docusaurus-search-local` (a local index built with the site, no service); `src/rehype/option-anchors.ts` gives each option row of a reference table an id (`run--observe`) at render time, `table-labels.ts` labels each table cell with its column for the stacked phone layout, `code-breaks.ts` lets paths in table cells wrap after `/`; `src/client/search-row.ts` moves a search hit on to the anchored row that holds the searched words, `search-focus.ts` keeps the search field from taking focus back when its index loads after a keyboard reader has tabbed past it |
| `website/ux/` | the documentation site's UX iteration loop, its own npm package (Playwright 1.65.0, axe-core 4.14.0, `node --test`), hermetic, no keys (`task ux:docs`, not part of `task check`): `core/` the generic core (probes, the layout contract, the screen-only reader, metrics, ratchet, gates, findings; `core/core.test.ts` refuses any import of the site or the adapter), `adapter.ts` the site's slots (the pages of the built sitemap, viewports, themes, always-visible elements), `scenarios/` the findability tasks with their truth and the scenario cards, `harness/server.ts` serves `website/build` (or `UX_BUILD`) under `/spindle/`, `e2e/` the L2 layout contract per page, the L3 screen-only reader per task, break-tests and one assertion per finding, `baseline.json` the ratchet (`task ux:docs:baseline`, `DECISION=<id>` for a worse value), `known-failing.json` gate failures marked with their open finding, `findings/UXF-nnn.md`, `rounds/R-nn/` (`task ux:docs:round ROUND=R-nn`) |
| `examples/environments/` | `laptop.toml`, `postgres.toml` (`store.durable` = `postgres`, the database named by the `database_*` settings), `laptop-processes.toml` (the same with `channel = tcp`), `microvm.toml`, `browser.toml` (`store.durable` = `indexeddb`, `ingress.network` = `service-worker`, `external.*` = `decisions-file`), `node.toml` (every store `memory`, `ingress.network` = `node`, `external.*` = `decisions-file`) |
| `examples/placements/` | `rally-processes.toml`: the three rally components on one process target, for `deploy` |
| `examples/rally/` | the example system: one table, two players, three components |
| `conformance.toml` | what `task check:conformance` holds: the exact set of scenarios that execute, the skipped and the known-failed counts |
| `conformance-known-failures.json` | absent: no scenario is known to fail, and `task check:conformance` passes no `--known-failing`, so every executed scenario must pass. When one is known to fail, the `ess-known-failures/1` declaration goes here (each scenario, why, its tracking record, bound to the suite, specification and `build()`), the task gains `--known-failing conformance-known-failures.json --accounting-out target/conformance/accounting.json`, and `known_failed` in `conformance.toml` counts it. An empty `failures` list is refused (`known-failures.malformed`), so with none the file is deleted, not emptied |
| `docs/design/spindle.md` | design, decisions (§11), milestones (§12), the rally showcase (§13) |

## Rules

- **Running code is Rust**, clap derive for the command line. No Python; POSIX sh only for the gate's
  helpers in `scripts/` (`check-ess-pin.sh`, `changed-paths.sh`, `within.sh`).
- **ESS is read through its crates.** Parse, assemble and compile with `ess-domain` and
  `ess-compiler` at the pinned tag; never re-implement ESS parsing, validation or guard
  evaluation. A document `ess specify validate` refuses must be refused here too.
- **Capabilities are derived, never authored.** Do not add a field to a specification or a bundle
  that lists capabilities. A new capability is a new derivation rule in
  `crates/spindle-capability/src/derive.rs`, a row in the README table and a test.
- **No technical words in a specification.** A specification never names a database, a protocol
  or a queue. Those live in an environment document or a runtime implementation.
- **The overlay is open.** Runtime defaults first; do not add an overlay document or an ESS
  keyword for deployment defaults without a recorded decision in the design (§11).
- **Out of scope:** the `service-sdk` repository. Do not read it, depend on it or copy from it.
  `eventlog` may be used for storage.
- **Confidentiality.** This repository is public. No name of an external company, customer,
  product or host, and no absolute home-directory path, in any file or commit message.
- No comments in `Cargo.toml`, `Taskfile.yml`, workflow files or environment documents.
- Builds: `CARGO_INCREMENTAL=0`, the tree's own `target/`; check `df -h /` first. While
  implementing, build only the targets you change
  (`cargo test -p <crate> --lib`, `--test <crate> <module>::`); `cargo test -p <crate>` links
  every test binary of the crate and runs once, at the gate.
- Integration tests: one binary per crate, `tests/<crate>/main.rs` with one `mod` per file
  beside it; a new test file is a new `mod` line there, never a new `tests/*.rs`. Only a test
  that holds process-wide state keeps its own binary: `crates/spindle-telemetry/tests/blocking.rs`
  (a global allocator) and `crates/spindle-qemu/tests/context_ids.rs` (every guest context id of
  the process); `spindle-docs` refuses any other. A test that re-runs its own binary names itself
  with its module path (`--exact <module>::<name>`).
- Tests that need a directory use `tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))`.
- A platform type is named by its crate's alias, never by a fixed width: `rustix::fs::RawMode`
  is `u32` on Linux and `u16` on Apple systems (PR 58: a `u32` umask in a kernel test passed
  the Linux gate and failed CI's `macOS` job). A Linux host cannot run that job's
  `cargo check --target *-apple-darwin`, because `ring` needs an Apple C compiler; this rule is
  the local gate's only guard.
- A change that removes or renames an `adversary_` test names its story (`story:<id>`) in a comment in that hunk; the organisation's release check refuses a release whose diff removes one otherwise.
- Planning store mutations use `aep plan artifact` only. Scratch bodies go in
  `.engineering/drafts/`, which is git-ignored.
- Every `aep` write runs with `AEP_ACTOR=human:operator`; no personal login appears as an actor in
  this public repository.
- Use managed worktrees for changes; keep the primary checkout clean.

## Gate

```console
task check
```

Steps (`Taskfile.yml`): `aep plan artifact validate`, `ess specify validate` on `ess` and
`examples/rally/ess`, the three observe contract checks (`check:the_observe_domain_validates`,
`check:the_generated_types_have_no_drift`, `check:every_fixture_answer_validates_against_its_schema`),
`check:ui` (`pnpm` test, typecheck and build in `ui/`), `task docs-check`, the wasm and browser
lanes, each timed by `scripts/within.sh 120` and built in the `wasm-gate` profile (`check:a_service_worker_serves_a_specification` and `check:the_static_bundle_builds` among
them, which need `wasm-bindgen` and `wasm-bindgen-test-runner` of the locked `wasm-bindgen`
version and a WebDriver on `PATH`), the Node lane (`check:node_serves_a_specification`, which needs `node` 22 and the same
`wasm-bindgen`), `cargo fmt -- --check` (workspace members only: the generated `spindle-observe-api` is held byte-exact by the drift check instead),
`cargo clippy --workspace --all-targets --locked -- -D warnings`,
`check:the_tests_pass_within_the_budget` (`cargo nextest run --workspace` after its `--no-run`
build, under `scripts/within.sh 120`; `.config/nextest.toml` kills a test at 60 s; the ten slowest
tests printed; `cargo-nextest` on `PATH`; dependencies build at `opt-level = 1`;
`NEXTEST_TEST_THREADS` dropped, so the profile's 8 threads run: slot sets it to a build-node job's
width, the node's free cores at the job's start, 1 or 2 on a busy node, which ran the step 347 s;
every nextest run of the Taskfile drops it, held by `scripts/gate-scripts.adversary-test.sh`). The ESS pin is the `tag` of `ess-compiler`,
`ess-domain` and `ess-primitives` in `Cargo.toml`; CI installs the `ess` CLI of the same version
(`.github/workflows/ci.yml`, `ESS_VERSION`), `ess/ess-inputs.yaml` requires it exactly, and
`ESS_TOOLCHAIN` in `Taskfile.yml` and `.cargo/config.toml` routes every `ess` a task or a test
starts to it. Move them together; `check:the_ess_pin_is_one_release` fails when they differ.

The build node that runs the local gate has no WebDriver. The lanes
`check:the_browser_store_keeps_state_in_indexeddb` and `check:a_service_worker_serves_a_specification`
run only on the forge, in headless Firefox with geckodriver from the `ubuntu-24.04` runner image.
Until the node has geckodriver (pinned 0.37.1; the node has Firefox 159, the forge 160), a pull
request's node gate cites the forge run of the same head for those two lanes.

VM tests, and tests that start a user namespace, are `#[ignore]`d: the Gate's runner refuses
unprivileged user namespaces. `task check:vm` runs them on a host with `/dev/kvm`,
`qemu-system-x86_64`, `unshare`, `nsenter`, `ip` and, for the QEMU telemetry case,
`/dev/vhost-vsock`; the Firecracker cases also need
`SPINDLE_FIRECRACKER` (the binary) and `SPINDLE_FIRECRACKER_KERNEL` (an uncompressed guest
`vmlinux`). CI's `Firecracker VM` job (`.github/workflows/ci.yml`, `ubuntu-24.04`, not a required
check) runs `task check:vm` alone as its last step, after it opens `/dev/kvm` and
`/dev/vhost-vsock` to the runner user (a udev rule for `/dev/kvm`), sets
`kernel.apparmor_restrict_unprivileged_userns=0`, makes `/boot/vmlinuz-*` readable and installs
`musl-tools` and `qemu-system-x86`; it sets neither Firecracker variable. Before the tests,
`task check:vm` runs `task vm:firecracker`: `scripts/firecracker-fetch.sh` fetches the
Firecracker release and the guest `vmlinux` that `scripts/firecracker-pins` names (one URL and one
sha256 each, the only place they live) into `target/firecracker/`, checks both with
`sha256sum --check`, and downloads nothing when both are there with their pinned digests. The test
command sets `SPINDLE_FIRECRACKER` to `target/firecracker/firecracker` and
`SPINDLE_FIRECRACKER_KERNEL` to `target/firecracker/vmlinux`, over any value of the caller, so a
local run and the job run the same Firecracker and kernel and the test step makes no network
call. The fetch, like every `curl` download of the workflows and `scripts/`, retries on any error
(`--retry 5 --retry-all-errors --retry-max-time 120`; `--retry` alone ends at once on an answer
such as HTTP 618), held by `check:every_download_retries_every_error`
(`scripts/check-downloads.sh`). No script under `scripts/` passes `echo` a backslash, held by
`check:no_script_passes_echo_a_backslash` (`scripts/check-echo.sh`): the forge's `/bin/sh` is
dash, whose `echo` reads `\047` or `\n` as an escape, and this host's is bash, which prints them as
they are; `printf '%s\n'` writes the same text on both. A failed fetch does not stop the test step: the QEMU cases still run and the Firecracker
cases fail naming what is missing; after the test step `scripts/firecracker-fetch.sh --check`,
which downloads and writes nothing, fails `task check:vm`. To move a pin, change its line in
`scripts/firecracker-pins`, URL and digest together.
`task check:vm` also runs `task vm:guest-binaries`, which builds the
static guest binaries of both launchers once (`b10x-spindle`, `spindle-qemu-init`,
`spindle-qemu-probe`, `spindle-guest-init`; release, stripped, `x86_64-unknown-linux-musl`) into
`target/x86_64-unknown-linux-musl/release`, and sets `SPINDLE_GUEST_BIN_DIR` to that directory
on the test command, over any value of the caller. It runs the tests of both crates with
`cargo nextest run --run-ignored all` on the default profile: `.config/nextest.toml` kills a test
at 60 s and counts it as failed, every test runs whatever fails before it (`fail-fast = false`),
the run after its `--no-run` build ends within 120 s (`scripts/within.sh`), and the ten slowest
tests are printed. A VM test's own waits, added up in the order it runs them, stay within 55 s: a
test that waits for several microVMs or matches in turn gives them one deadline (`BOOT` and
`BOOT_TIMEOUT` 45 s, the rally's `MATCH_WITHIN` 45 s). The launchers' own waits come on top of
them: the QEMU launcher waits up to 10 s for its namespace on its first launch
(`crates/spindle-qemu/src/namespace.rs`); the Firecracker launcher up to 10 s for its namespace on
its first launch (`crates/spindle-firecracker/src/namespace.rs`) and, on each launch, 10 s for
Firecracker's API socket (`lib.rs`) and up to 10 s for each read and each write of its API
requests (`api.rs`). So a test's own waits do not bound it; the runner's 60 s kill does. A VM test never builds the guest binaries: it reads them from
`SPINDLE_GUEST_BIN_DIR` (default `target/x86_64-unknown-linux-musl/release`) and fails naming
the missing path and `task check:vm`. The QEMU cases look them up before the host's VM
prerequisites, so this holds on a host without KVM too; the QEMU adversary cases that are not
ignored skip with that reason. The lookup does not check that the binaries are current: a VM run
outside `task check:vm` (`cargo nextest run --run-ignored all`, or `task check` on a KVM host,
where those adversary cases run) runs `task vm:guest-binaries` first, or it boots whatever an
earlier build left.

PostgreSQL tests (`postgres::` in the kernel, host and CLI test binaries, `state_move::` in the kernel and CLI ones) that reach a database are
`#[ignore]`d too. `task check:postgres` runs them against `SPINDLE_TEST_DATABASE_URL` (a loopback
PostgreSQL 13 or later, a role that may create schemas, roles and tables) and
`SPINDLE_TEST_DATABASE_CA` (the PEM CA of that server's TLS certificate, for the hosted cases); CI's
`PostgreSQL` job starts PostgreSQL 17 with TLS and runs it. Without `SPINDLE_TEST_DATABASE_URL`,
`scripts/postgres-lane.sh` starts a throwaway cluster under `target/` (`initdb` and `pg_ctl` from
`SPINDLE_PG_BIN`, else `PATH`; a warning when the major is not CI's 17; CI's `en_US.UTF-8` locale
where `locale -a` lists it, else `C.UTF-8` with a warning), runs the lane against it over TLS, and
removes it; the task fails when its directory or postmaster is left. The cluster and the lane run
on 4 CPUs there, as on CI's runner, whose 4 CPUs are 2 cores of 2 threads: `taskset` on a block
of 4 of this machine's CPUs drawn at random, taken core by core with each core's hyperthreads
(`SPINDLE_PG_LANE_CPUS=<n>` names another count, `0` every CPU), and nextest runs the
`postgres` profile's 8 threads, `NEXTEST_TEST_THREADS` dropped (a build wrapper sets it to its
own width). The lane runs its tests in one nextest run under `scripts/within.sh 100`, none alone
after the rest, and then fails naming each test that took over 15 s (`scripts/each-test-within.sh`
on the run's JUnit report, its own cases in `task check:each_test_within_fails_over_its_bound`): a case that judges what a scan costs counts PostgreSQL's reads of the event table
(the rows `pg_stat_user_tables` and `pg_stat_user_indexes` count, read once the case's
sessions have ended: `crates/spindle-kernel/tests/spindle-kernel/postgres_reads.rs`) instead of
timing it, as a time flips under load. On a 32-CPU build node the unpinned lane's run took 48 to
73 s where CI's took 79 to 115 s and failed at 106 s; pinned, `main`'s took 80 to 84 s in three
runs. That script is the one home of
the server options (TLS, `max_locks_per_transaction`, `max_connections`): CI's `docker run` passes
the image exactly what `postgres-lane.sh options` prints, and `task check` refuses any other way the
`postgres` job could set a server option or reach another database, and any other job that runs the
lane or starts a PostgreSQL image (`scripts/check-postgres-options.sh` pins the job's `docker run`
line and the lines that write the database's URL and CA; a change to them changes the check). The tests reach the cluster on `127.0.0.1`:
where a build wrapper runs `cargo nextest` on another machine, run the whole task on that machine.
`task check:postgres-lane-script` and `task check:postgres-lane-adversary` check the script itself
on real binaries.

## Documentation

The site is `website/`, published at <https://beyond10x.github.io/spindle/>. Humans read
[`README.md`](README.md); the site holds the concepts, getting started, the rally example, the CLI
reference and the status page.

- Generated, never edited by hand: `website/docs/reference/cli.md` (from `spindle_cli::cli`) and
  `website/docs/status.md` with `website/data/status.json` (from `crates/spindle-docs/src/status.rs`).
  `task docs-generate` rewrites them; `task docs-check` fails on drift.
- A `shipped` status item names its test as `file::function`; `generate` refuses one that does
  not exist (`crates/spindle-docs/src/status.rs::every_shipped_item_names_a_test_that_exists`).
  Anything not on `main` is `planned`.
- A change to a command, a capability rule or a crate changes the site, `README.md` and this file
  in the same commit. Commands on a page are run and their output pasted from the run.
- Hand-written pages stay passive Markdown: no `{` and no capitalised tag outside code
  (`generate --check` refuses them). Admonition titles use brackets, `:::caution[Planned]`.
- Build the site: `task website` (`npm ci --allow-git=root`, `npm run build`,
  `npm run typecheck`). Workflows: `.github/workflows/pages.yml` (`Documentation validation`:
  generated-page check, site build, site typecheck, `spindle-docs` tests and provenance, artifact `b10x-project-site` on `main`) and
  `.github/workflows/b10x-docs-site.yml` (`Documentation site`: deploys through the Website's
  `project-site.yml` after a green bot push to `main`). Every job of `ci.yml` and `pages.yml`
  first runs `scripts/changed-paths.sh github`, the one path list (`task
  check:changed_paths_are_classified` tests it): a pull request that changes only `.engineering/`
  and Markdown outside `website/` that no test reads skips every later step of
  every job; one that also changes `website/` runs only `pages.yml`'s steps; any other runs
  everything. Only "The job's start" of the Gate, macOS and Build documentation jobs runs before
  it: it writes `KPI_JOB_STARTED`, and the step "Hold the job's wall time" records
  `ci.<job>.wall_ms` and checks lane `ci` against `kpi/baseline/ci.json`, or prints `not held:
  cache miss` when the rust-cache step (`id: cache`) restored no cache by its exact key;
  `scripts/kpi-ci-span.sh` reads the same span from the jobs API for `task kpi:seed`
  (`story:kpi-ci-job-figures`). The Gate's `build.gate.test_build_ms` holds the same rule: the
  Gate step gets `KPI_CACHE_HIT` from that step, and on CI with any value but `true`
  `scripts/kpi-cache-hit.sh` prints `kpi: build.gate.test_build_ms: not held: cache miss, ...`,
  records nothing and `task check:kpi` passes `spindle-kpi check --not-held` for it; off CI
  (`KPI_CACHE_HIT` unset) it is recorded as before. The rust-cache key hashes the version of every
  installed toolchain, so each job runs `scripts/only-the-pinned-toolchain.sh` right before its
  rust-cache step: it uninstalls every toolchain but the channel `rust-toolchain.toml` pins, and a
  runner image's own stable no longer moves the key. Every toolchain step installs that channel.

## Publishing

Commits and pushes are `b10x-bot[bot]` through `b10x-gates bot`; every GitHub write goes through
`b10x-gates api`. The crates are `publish = false`; nothing goes to a registry.

### Cutting a release

Tags are bare semantic versions (`0.1.0`); `CHANGELOG.md` follows Keep a Changelog. A release is
cut from `main`:

1. On a branch from current `origin/main`, set `version` under `[workspace.package]` in
   `Cargo.toml` and refresh `Cargo.lock` (`cargo update -w`). Rename `## [Unreleased]` in
   `CHANGELOG.md` to `## [<version>] - <YYYY-MM-DD>` and open a new empty `## [Unreleased]` above
   it. Set the `b10x-spindle <version>` line `website/docs/getting-started.md` prints for
   `b10x-spindle --version` (UXF-018's test in `website/ux` fails on any other). Where `conformance-known-failures.json` exists, rebind it to the version: `implementation`
   is `b10x-spindle <version>` and `implementation_build` is `sha256:` of that string
   (`spindle_conformance::build`); otherwise `check:conformance` refuses the declaration. Where it
   does not, as now, there is nothing to rebind: `check:conformance` reads no declaration.
2. Run `task check`, exit 0.
3. Commit `chore: release <version>` through the bot (`git add <paths> && b10x-gates bot --
   commit -F <file>`), push the branch through the bot and open the pull request through
   `b10x-gates api`. It changes `Cargo.toml`, so `release.yml` runs on it, and its `kpi` job holds
   the sizes the tag will publish against `kpi/baseline/artefact.json`. When `kpi` fails there (a
   size over its 1 % band, or any shrink), take the sizes in on the branch before merging: `gh run
   download <run> -n kpi-measured -D kpi-measured`, then `task kpi:take LANES=artefact
   MEASURED=kpi-measured COMMIT=<the run's merge commit>` (with `AUTHORIZED_BY=<decision id>` for
   a worse value). The directory sits in the tree, outside `target/` and outside every path
   `.gitignore` names, because a run on a build node receives neither; take refuses an empty or
   missing one (exit 2) and ends with a line naming the directory and the figures it read. Remove
   it after the take, and commit `kpi/baseline/artefact.json` through the bot and push. Merge with a merge commit only
   once CI's `Gate` and the release workflow run are green on the head that carries the take-in,
   when one was needed. `git fetch` and confirm the merge commit on `origin/main`.
4. Tag that merge commit and push the tag through the bot:
   `b10x-gates bot -- tag -a <version> <commit> -m "spindle <version>"`, then
   `b10x-gates bot -- push origin <version>`. Released tags are immutable.
5. Create the release page through the bot, so it is authored by `b10x-bot[bot]`:
   `b10x-gates gh --policy <policy> --repository beyond10x/spindle -- release create <version>
   --verify-tag --title <version> --notes-file <file>`, the notes being the version's
   `CHANGELOG.md` section. Never with a personal `gh` login; such a page is deleted and recreated
   under the bot.
6. The tag push starts [`release.yml`](.github/workflows/release.yml). It checks that the tag is
   annotated, on `main`, equal to the workspace version and named by a dated `CHANGELOG.md`
   heading; waits for CI's `Gate` and `macOS` checks to be green on the tagged commit; builds the
   observe UI once and `b10x-spindle` with it embedded for `x86_64-unknown-linux-gnu`,
   `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-apple-darwin` (`macos-15`)
   and `x86_64-apple-darwin` (`macos-15-intel`); and uploads
   `b10x-spindle-<version>-<target>.tar.gz` and `SHA256SUMS`, each with its signature bundle, to
   the page once it exists. The two
   gnu binaries link against glibc 2.17 through `cargo auditable zigbuild --target
   <target>.2.17`; `scripts/release-linux-binary.sh` fails the row on any `GLIBC_` symbol version
   above 2.17 (`objdump -T`) and runs `--version` in `debian:bookworm`. The musl binary is built
   by `cargo auditable zigbuild` too; the script fails the row unless it is static (`file`, no
   `INTERP`, no `NEEDED` in `readelf`) and answers `--version` in Alpine. Both images and zig,
   cargo-zigbuild and cargo-auditable are pinned by digest or checksum in the workflow. On macOS
   the in-process commands run as on Linux; the microVM launchers, vsock, `/proc` resource
   readings and the parent-death signal are Linux-only and compile to a declared refusal there.
   CI's `macOS` job checks and lints the workspace for both macOS targets and runs the in-process
   test lanes and the off-Linux refusals of the microVM crates. A target is added as a matrix row
   in the `build` job and a name in the `sbom`, `sign` and `kpi` jobs' `targets`, with the `sbom`
   job's count of targets and a `published_binary_bytes` variant and catalogue entry in the
   artefact lane. It never creates or edits the page and never replaces an asset. The
   `image` job, one row per gnu target on a runner of its architecture (`linux/amd64`,
   `linux/arm64`), builds [`Containerfile`](Containerfile) from the archive the `build` job checked:
   `gcr.io/distroless/cc-debian12:nonroot` pinned by digest, the binary copied in with
   `--chmod=0555` (no setuid, setgid or sticky bit), `USER 65532:65532`, `ENTRYPOINT
   ["/b10x-spindle"]`, no `RUN`. `scripts/release-linux-binary.sh` refuses the Containerfile
   otherwise (`containerfile`), and, on the image loaded into the runner's Docker,
   refuses a `--version` other than the release's (`image-version`), a configured user that is not a
   numeric UID other than 0 (`image-user`) and a `run` on `0.0.0.0` with a trusted caller header and
   secret that does not answer `GET /__spindle/live`, `/livez` and `/readyz` 200 without the secret and `/__spindle/seed` 403 without it and 200 with it from the
   host through the published port (`image-answers`, on `examples/rally`). The `image` job holds no
   package scope and records the checked image's ID. On a tag run only, once the `gate` job is
   green, `image-push` (one row per architecture, the only job besides `image-manifest` with
   `packages: write`) rebuilds the image reproducibly (the commit's time as `SOURCE_DATE_EPOCH`,
   file times rewritten), refuses a rebuild whose ID is not the checked one, and pushes that build
   by digest, untagged. `image-manifest` tags the manifest list of both digests
   `ghcr.io/beyond10x/spindle:<version>` when `ghcr.io` answers that the tag is not found; a tag
   that already lists exactly the two checked images (a re-run or a re-dispatch) is left as it is;
   a tag listing anything else is refused and never moved, and so is any other answer of the
   registry. It writes the list's digest to `IMAGES` (`images-line`) and to its summary, and refuses
   a list that is not exactly `linux/amd64` and `linux/arm64` with each checked image on its own
   platform (`manifest-list`), then signs the list with cosign by that digest, never by its tag.
   `sign` checks each artifact against the hash its job wrote, lists them, `IMAGES` included, in
   `SHA256SUMS`, signs each archive, the SBOM, `IMAGES` and `SHA256SUMS` with cosign keyless into
   `<asset>.sigstore.json`, and attests the build provenance of each and of the image's manifest
   list by its digest with `actions/attest-build-provenance`, kept in the repository's
   attestations. `sign` is the only job with `attestations: write`, and with `image-manifest` the
   only one with `id-token: write`; neither runs on a pull request. cosign is the release binary
   `cosign-linux-amd64` of v3.1.6, checked with `sha256sum --check --strict` against its pinned
   sha256 before it runs, in each job that fetches it; every action is pinned by commit.
   `publish` uploads each asset with its bundle and refuses one already on the page; it then
   downloads them back and verifies each with `cosign verify-blob` and `gh attestation verify`
   (each attestation must be signed by `release.yml` at `refs/heads/main` or at the tag's ref,
   each at the tag's ref must name the tagged commit, and one must name the commit expected for
   the run: the tagged commit on a tag push, `github.sha` on a backfill; `gh` must print one JSON
   list), refuses a copy of one archive with one byte changed, and
   verifies the image with `cosign verify` and `gh attestation verify oci://<line>`, each command
   and its output in the run's summary; a failed check fails the run. The signing identity is
   `https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/<version>`, or
   `@refs/heads/main` for a backfill. The stub cases of
   `task check:the_release_binary_checks_refuse_what_they_must` test every mode and run the
   workflow's tag, checksum, cosign install, signing, upload and verification steps on stub tools,
   and check the permissions of every job, refusing a `jobs:` section whose jobs are not each a
   `<name>:` line at 2 spaces with their keys at 4, or whose keys are quoted, escaped or written in
   flow style at any depth, under gawk and mawk alike. A pull request that changes the
   workflow, the script, the Containerfile, `Cargo.toml` or `kpi/baseline/artefact.json` runs the
   builds and the `kpi` job, builds and checks both images, and
   publishes and pushes nothing. `workflow_dispatch` with `tag` backfills an existing tag whose
   page lacks the assets: a version older than 0.26.0 without a root `Containerfile` builds no
   image, and `publish` uploads the archives, the SBOM and `SHA256SUMS`, signed, without
   `IMAGES`; for 0.26.0 or later a commit without one fails `provenance`, naming the file. A
   backfill is dispatched from `main`: `provenance`'s first step fails a `workflow_dispatch` run
   from any other ref before anything is built or signed. It is signed by the workflow at
   `refs/heads/main`, and its attestations name the commit of `main` the workflow ran from
   (`github.sha`), not the tag's. Attestations of earlier runs stay beside a backfill's and pass:
   the tag run's at the tagged commit, and an earlier backfill's at another commit of `main`. A
   commit with one
   rebuilds the images, and their tag is left as it is only where the rebuilt images have the
   digests it lists, since a rebuilt binary that differs gives other images. `image-manifest`
   tags only on the registry's answer `<image>:<version>: not found`; any other error stops it.
   Before anything is pushed, signed or uploaded, the `kpi` job (after `ui`, `build` and `image`,
   which may be skipped; `contents: read` only) records the published `b10x-spindle` of each
   build row as extracted from its archive, `ui/dist`, `ui/dist-panel` and, when `image` ran,
   each checked image's uncompressed size (`image-size-<target>`, written on every event), uploads
   `target/kpi/measured/` as `kpi-measured`, and runs `spindle-kpi check --lane artefact` for jobs
   `release` and `release-image` against the release tag before the commit (`git describe` on
   `HEAD^`); `image-push`, `image-manifest`, `sign` and `publish` need its success. A commit
   without `crates/spindle-kpi` prints `kpi: <tag> has no artefact lane
   (crates/spindle-kpi/Cargo.toml); nothing held` and passes. A tag whose `kpi` job failed stays
   where it is and nothing of it is published: take its sizes into `kpi/baseline/artefact.json`
   on `main` by a pull request (the next release pull request or one of its own), taken in with
   `task kpi:take` from the failed tag run's `kpi-measured` and `COMMIT=<the tag's commit>`,
   downloaded into a directory in the tree outside `target/` and outside every path `.gitignore`
   names (for example `kpi-measured/` at the root, removed after the take), because a run on a
   build node receives neither; take refuses an empty or missing one (exit 2). A pull request of
   its own merges once CI's `Gate` is green: its own release workflow run
   measures `main`'s merge commit, not the tag, so its `kpi` result is no merge condition there.
   Then backfill the tag with `workflow_dispatch`, `tag` and `baseline_from_main: true`, which
   holds the tag's sizes against `main`'s baseline (`git show $GITHUB_SHA:kpi/baseline/artefact.json`)
   instead of the tag's; without that input a backfill holds them against the tag's own.
7. Verify: the `Release` run for the tag succeeded; the page is authored by `b10x-bot[bot]`, is
   Latest and resolves to the tag's commit; it carries one archive per target, the SBOM, `IMAGES`
   and `SHA256SUMS`, each with its `<asset>.sigstore.json`, and `sha256sum --check SHA256SUMS`
   passes on the downloaded assets. The `publish` job's summary shows each check below passing;
   to repeat one, with `id` the identity
   `https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/<version>`:
   `cosign verify-blob --bundle <asset>.sigstore.json --certificate-identity <id>
   --certificate-oidc-issuer https://token.actions.githubusercontent.com <asset>` and
   `gh attestation verify <asset> --repo beyond10x/spindle --signer-workflow
   beyond10x/spindle/.github/workflows/release.yml` for each asset;
   `cosign verify --certificate-identity <id> --certificate-oidc-issuer
   https://token.actions.githubusercontent.com <line>` and `gh attestation verify oci://<line>
   --repo beyond10x/spindle --signer-workflow beyond10x/spindle/.github/workflows/release.yml` for
   the image. The line in
   `IMAGES` resolves to a manifest list of `linux/amd64` and `linux/arm64`
   (`docker buildx imagetools inspect <line>`), `docker run --rm <line> --version` prints
   `b10x-spindle <version>`, and the `spindle` package on `ghcr.io` is public.
