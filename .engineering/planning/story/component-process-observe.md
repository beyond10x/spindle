---
format: aep.planning-md/3
id: story:component-process-observe
kind: story
status: implemented
title: Every component process of a split run answers the reserved routes
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:metric-families-route
- depends_on: story:run-one-component
- depends_on: story:live-topology
- depends_on: story:front-ingress
- depends_on: story:cross-component-view-refused
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w57_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/component_observe.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/run_component.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/host/reader.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/admission_durations.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/topology.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w57_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/topology.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: cited
  path: website/docs/examples/rally.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T14:54:51Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "proposed", to: "active", at: "2026-12-01T14:54:51Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "active", to: "implemented", at: "2026-12-01T17:29:56Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":2,"review_outcome":11}}}
---
# Every component process of a split run answers the reserved routes

## Outcome

`run --component <name> --observe` answers `GET /__spindle/metrics`,
`GET /__spindle/metrics/families`, `GET /__spindle/requests` and `GET /__spindle/topology` for the
component it runs. Today `--observe` beside `--component` exits 2 before anything is loaded.

- A component reached over the network answers the four routes on its ingress, behind the
  ingress's own guard: the token of the setting `ingress_token` and a `Host` of
  `127.0.0.1:<port>` or `localhost:<port>`, and, where the ingress trusts a front's caller, the
  proxy's secret in `Spindle-Proxy-Secret` (D1).
- A component reached in process only answers them on `--observe-listen <ADDR>`, a loopback
  address, guarded the same way, by the same setting (D2, D3). That listener routes no command
  and no view: every other path answers `404`. It is bound before the link wait, as the ingress
  is, so its guard answers `401` and `403` at once.
- Before anything listens, `run --component` exits 1 naming the flag or variable, in this order:
  `--observe` without `--observe-listen` on a component reached in process only;
  `--observe-listen` on a component reached over the network; an `--observe-listen` address off
  loopback; `--observe-listen` without `SPINDLE_SETTING_INGRESS_TOKEN`.
- `--observe-requests` and `--observe-series` are taken beside `--component`, with the meaning
  they have on a served run.
- `spindle_commands_total` and every other family count only what this process ran: its own
  component's commands, bindings, stores and requests. Summed over the processes of a split run,
  `spindle_commands_total` equals what one process reports after the same commands.
- The external causes the component answers are noted on the recorder of the one surface it
  observes on, its ingress's or its observe listener's, as a served run notes them (D6):
  `spindle_external_causes_total`, `spindle_external_answer_duration_seconds` and the topology's
  `asks` edges count them.
- A component process writes one `spindle_admission_duration_seconds` sample, for its component
  (D8), as the epic's "admission once per component at start" asks
  (`.engineering/planning/epic/runtime-observability-depth.md:25-26`).
- `GET /__spindle/topology` holds the domains the process's component owns, with their commands,
  views, events and external causes, and the bindings that carry one of its events or invoke one
  of its commands; no node of another component's domain and no edge to one (D4). A process that
  runs every component answers the whole graph, as today.
- As every request there, a scrape that passes the guard waits until every link is up, and is
  answered on the thread that runs the component's commands.

`deploy` passes none of these flags, so its instances are unchanged (D5). Traces across processes
are `story:trace-crosses-processes`; the front's reserved routes stay out of the epic.

Relations:

- `decomposes epic:runtime-observability-depth`.
- `depends_on story:metric-families-route`, `story:run-one-component` and `story:live-topology`,
  as drafted. All three are implemented.
- New: `depends_on story:front-ingress` (implemented) and `story:cross-component-view-refused`
  (status `active`, its Delivered section names wave 56). Both changed the component's ingress
  this story extends (`crates/spindle-cli/src/component.rs:731-798`).
- `story:trace-crosses-processes` `depends_on` this story (recorded by the coordinator): it reads
  rally's in-process players through `--observe-listen`.

Every line reference is read at 6d220ff56 (`wave/56`, wave 56 integrated and closed).

## Why

The epic's outcome: "a served run and every component process answer `/__spindle/metrics`,
`/__spindle/metrics/families`, `/__spindle/requests` and `/__spindle/topology`"
(`.engineering/planning/epic/runtime-observability-depth.md:18-22`), and its acceptance line "With
rally split into three `run --component` processes, each process answers the four routes for its
own component" (`:60-61`). This story is order 9 in the epic's table (`:108`).

### How `run --component` and `run --front` start today

- `--component` conflicts in clap with `--observe`, `--observe-requests` and `--observe-series`
  (`crates/spindle-cli/src/cli.rs:1373-1375`), so they exit 2. The delivered case
  `a_served_flag_with_component_is_refused` holds that
  (`crates/spindle-cli/tests/spindle-cli/run_component.rs:1039-1041`, `:1060`).
- `main.rs` hands `component::run` a `Linking` with no observe field
  (`crates/spindle-cli/src/main.rs:279-311`; `crates/spindle-cli/src/component.rs:34-52`).
- `admit` builds the decider (`component.rs:250-268`) before the host opens (`:323-325`). The
  decider is built with no recorder: `crate::decisions::deciding(&answers.calling(calls), None,
  None)` (`:217`).
- `link` builds the ingress after admission (`:533-538`). `ingress` reads
  `SPINDLE_SETTING_INGRESS`, refuses an address off loopback (`:744-746`), requires
  `SPINDLE_SETTING_INGRESS_TOKEN` (`:747-754`), builds the surface reaching the component alone
  (`:755-773`), prints one `not served` line per view refused across processes (`:774-781`), and
  binds a guarded listener, linking where the run waits for its links (`:783-796`). The surface is
  never made observing.
- A component not reached over the network gets no ingress (`:738-740`); `run` checks the
  trusted-caller flags and the ingress variable against the component's reach (`:430-449`).
- The loop answers each request on the host's thread (`serve`, `:809-821`) after the links are up
  (`run` passes `serving: false` to `link`, `:451`).
- `run --front` conflicts with the three observe flags too (`cli.rs:1419-1421`). Its surface has
  no recorder, so the listener answers every path under `/__spindle/` but the probes `404`
  (`crates/spindle-ingress/src/observe.rs:1390-1461`). The epic leaves the front's reserved routes
  out (`runtime-observability-depth.md:129`); this story does not change the front.

### What `--observe` does on a one-process `run`

- The surface is made `observing_series`, with the panel where it was built
  (`crates/spindle-cli/src/serve.rs:524-530`). The recorder is taken from the surface and handed to
  the decider (`:573-576`; `crates/spindle-cli/src/decisions.rs:138-150`), so each external
  answer is noted.
- The listener answers `requests` and `metrics/families` itself, and hands `metrics` and
  `topology` to the host (`crates/spindle-ingress/src/listener.rs:1204-1240`). Where it has no
  reader, as a component's guarded ingress has none, they arrive as `Asked::Hosted` and are
  answered on the host's thread (`crates/spindle-ingress/src/router.rs:487-495`,
  `observe.rs:1463-1478`). So the routes need no new code in `spindle-ingress` to be served on a
  component's ingress.
- On a surface that proves callers, every route under `/__spindle/` but the probes needs the
  proxy's secret (`listener.rs:1172-1194`). A guarded listener also needs the token and the `Host`
  (`listener.rs:462-471`). That guard refuses in the listener's own task, before anything is
  handed to the host (`listener.rs:1144-1151`), so it answers while the run still waits for its
  links.

### What a component's host reports

- A component host places its component alone (`crates/spindle-host/src/host/component.rs:571`).
- The metrics walk `Reader::placements` (`crates/spindle-ingress/src/observe/metrics.rs:826-831`),
  and `Reader::rows` skips an entity whose owner the host does not run
  (`crates/spindle-host/src/host/reader.rs:170-211`). So a component's scrape already counts only
  its own commands and rows. No metrics code changes.
- `spindle_commands_total` is labelled `command` and `outcome` (`metrics.rs:116-123`) and read from
  the host's counters, which count bound and ticked commands too.
- A component host times no admission: `open_component` admits through `spindle_capability::admit`
  untimed (`crates/spindle-host/src/host/component.rs:566-579`) and opens with no durations
  (`:590`), while a served run times each component (`crates/spindle-host/src/admission.rs:62-130`,
  `crates/spindle-host/src/host.rs:1199`). So a component writes no
  `spindle_admission_duration_seconds` (`reader.rs:148-153`). D8 changes that.
- The topology is built from the whole IR: every domain, command, view, event and binding
  (`crates/spindle-ingress/src/observe/topology.rs:112-275`, the domain loops at `:128-170`, the
  bindings at `:207-245`). Only its numbers come from the placed components (`:67-89`). A
  component's topology would therefore show every other component's nodes with zero numbers. That
  is what D4 changes.

### The families route

`story:metric-families-route` answers `GET /__spindle/metrics/families` from a static list
(`observe.rs:1442-1449`, `metrics::families`), the same on every observing surface. A component
answers the same list. The families a component never writes stay listed, as on a served run that
has not counted them yet.

### Can "the split counts add up" be measured deterministically

Yes, on rally, with no periodic binding running:

- `rally_split_matches_one_process` sends the same `OpenMatch` and `Tick` commands to a served run
  and to the table of a split run, and asserts the same `MatchState` after each
  (`run_component.rs:411-504`). `MatchState` holds both paddles
  (`examples/rally/ess/domains/table.yaml:523-525`), which only `MovePaddle` moves, invoked by the
  players' bindings. So by the time each command is answered, the same bound commands have run in
  both.
- A split command is answered once what it led to has run on every process (`cli.rs:366-368`).
  The served run fires its bindings within the request.
- Neither run starts the periodic binding `tick`: no `host_context_match_id` is given. The case
  says so (`run_component.rs:404-405`), `served_rally` passes no setting (`:376-381`), and the
  case's `spindle` removes every `SPINDLE_` variable (`:321-334`).
- Each command is accepted by one component (`examples/rally/ess/components.yaml:7-11`, `:25-27`,
  `:39-41`). So each `(command, outcome)` series lives in one split process, and its sample there
  equals the one process's.

This is inferred from that delivered case, not measured: no counts were taken for this story.


## Decisions

- D1 (default A): where a component reached over the network answers the routes.
  - A (default): on its ingress.
    - The surface of the ingress is made `observing_series` with the flags' capacity and mode, as
      `serve.rs:524-530` does, without the panel. D6 says where it is built.
    - The routes are answered on the host's thread through `Asked::Hosted` (`router.rs:487-495`).
      The listener, the router and `observe.rs` do not change.
    - A scrape passes the ingress's guard: the token and the `Host`, and the proxy's secret where
      the ingress trusts a front (`listener.rs:1172-1194`).
    - The request log and `spindle_http_*` count the requests the ingress answered, as on a served
      run.
  - B: a listener of its own for every component. Not taken: a second port per networked process,
    and the recorder belongs to the surface (`crates/spindle-ingress/src/surface.rs:1821-1836`), so
    the ingress's requests would need one recorder shared by two surfaces.
  - C: both. Not taken: two places to scrape one process.
- D2 (default A): a component reached in process only.
  - A (default): `--observe-listen <ADDR>`.
    - It goes in `RunComponent` (`cli.rs:1345-1434`), with clap `requires` on `component` and
      `observe` (exit 2 without either).
    - In `component::run`, beside the reach checks at `component.rs:430-449` and before `link`
      (`:451`), the four checks of the Outcome run in the Outcome's order, each exiting 1. The
      token check is the last, so a case that sets the token sees the earlier checks alone.
    - The listener's surface is `Surface::new(ir, &[], None)`, made observing. It lists no
      component, so it routes no operation (`surface.rs:1762-1768`); this is inferred, not run.
    - It is bound where the ingress is bound, in `link` before the link wait (`:533-538`), linking
      (`listener.rs:496-511`), and held where the ingress is held (`Ingress`,
      `component.rs:492-507`). So `step` serves it (`:610-616`) and a drop closes it, with no new
      loop.
  - B: no listener; the control process's telemetry is such a component's only view
    (`story:control-process-metrics`). Not taken: the epic's acceptance asks each process
    (`runtime-observability-depth.md:60-61`).
  - C: also take `--observe-listen` beside an ingress. Not taken: two places to scrape one process.
    A later story can lift the refusal.
- D3 (default A): what guards the `--observe-listen` listener.
  - A (default): the ingress's guard. The token comes from the setting `ingress_token`
    (`SPINDLE_SETTING_INGRESS_TOKEN`), read as `:747-754` reads it for the ingress. Reason: every
    listener a launched instance opens on a shared host is guarded so (`listener.rs:462-466`).
    `deploy` gives the token only to an instance with an ingress
    (`crates/spindle-control/src/control.rs:681-684`), which D5 A leaves alone.
  - B: no guard, as a served `run --observe` on 127.0.0.1 has none. Not taken: other users of the
    host would read the request log.
  - C: a token file flag of its own. Not taken: a second secret for one process.
- D4 (default A): the topology of a host that runs part of the specification.
  - A (default): leave out what another process runs.
    - In `topology` (`topology.rs:112-275`), a domain is left out where a component the host does
      not place owns it (`Reader::placements`, `reader.rs:145-147`). Its commands, views, events
      and external causes go with it.
    - A binding is kept where the event it carries or the command it invokes is kept. An edge with
      either end left out is left out.
    - With every component placed, or with no component declared, nothing is left out. So one
      process answers byte for byte as before, and `ess/fixtures/observe/topology/tasks.json`
      does not change.
    - No schema change.
  - B: the whole graph, with numbers from this process only. Not taken: another component's
    commands show as idle nodes, and the epic asks for "its own component" (`:60-61`).
  - C: the whole graph, each node marked with its component. Not taken: it changes
    `spindle.observe.Topology` (`ess/domains/observe.yaml`), the generated types and the fixtures,
    which no acceptance line asks for.
- D5 (default A): how a launched instance turns it on.
  - A (default): the flags only. `deploy` passes none, and its instances keep sending their
    counters as telemetry frames (`component.rs:522-527`). A renderer can pass the flags on the
    command line.
  - B: the settings `observe` and `observe_listen`, read through clap `env`, as `--link-within`
    reads `SPINDLE_SETTING_LINK_WITHIN` (`cli.rs:1392-1398`). Not taken now: no consumer asks for
    it, and a placement would then need a token for a component without an ingress (D3).
- D6 (default A): one surface, one recorder, built before the host opens.
  - A (default): `admit` (`component.rs:233-356`) builds the one surface the process observes on
    before `Host::component_supplied` (`:323-325`): the ingress's surface where the component is
    reached over the network (D1), else the observe-only surface of D2. The surface depends only
    on the IR and the flags (`:755-773` reads nothing of the host but `host.ir()`).
    - Its recorder is handed to `deciding` in `answered` (`:193-218`, `:217`), as
      `serve.rs:573-576` does.
    - `link` then binds that same surface, as the ingress or as the observe listener. So the
      listener and the decider share one recorder, and a component reached in process only fills
      its external-cause families and `asks` edges too.
    - The `not served` lines (`:774-781`) are printed where the surface is built, still before
      the listening line.
  - B: leave the decider unobserved. Not taken: `spindle_external_causes_total`,
    `spindle_external_answer_duration_seconds` and the `asks` edges would stay empty on a
    component that answers causes.
- D7 (default A): the rally cases.
  - A (default): two new cases on the split rally. `each_rally_process_answers_the_four_routes`
    starts the three components alone; `the_split_counts_add_up` starts them and one served run.
    Each holds one deadline and a budget assertion (below). Reason: one outcome per case, and the
    delivered `rally_split_matches_one_process` keeps its meaning.
  - B: add `--observe` and the scrapes to `rally_split_matches_one_process`. No new process, but
    three outcomes in one delivered case. Not taken.
- D8 (default A): admission time on a component host.
  - A (default): `open_component` times its component's admission, from before `derive` to after
    `admit` (`host/component.rs:566-579`), as `admitting_with` times each component of a served run
    (`admission.rs:96-121`), and opens with that one duration in place of none (`:590`).
    `Reader::admission_durations` (`reader.rs:148-153`) then holds it, and the metrics write it
    unchanged (`metrics.rs:832-838`). `play --component` opens the same way and keeps the duration;
    it serves no metrics.
  - B: leave it out and give it to another story. Not taken: no story owns it, the change is a few
    lines in one function, and the epic names admission at every component process (`:25-26`).

## Acceptance

Each case fails before the change, or is named a guard. Every listener binds on loopback. No case
makes a network request off loopback or a model call. Each case ends within 60 s, every wait
bounded by its file's `START_WITHIN` (30 s in `run_component.rs`, and in `component_observe.rs`
through `front.rs`). The `spindle-cli`, `spindle-ingress` and `spindle-host` test steps stay
within 120 s. New cases go into each crate's one test binary.

Before the change, every CLI case below that starts a process with `--observe` exits 2 at once
(`cli.rs:1373-1375`), so it fails on its first assertion. A scrape is a `GET` carrying the token
and `Host: 127.0.0.1:<port>`.

Where a child binds `--observe-listen` itself, the case is in `run_component.rs` and its name is
added to `CASES` (`:117-124`): on Linux the child binds the case's own loopback host
(`127.53.45.<n>`, `host_of`, `:127-145`) at a port the case holds on `127.0.0.1` for its whole
life (`ports`, `:151-173`), as `run_component.rs:9-12` describes. The new names take places 7 to
12, in the order listed below. Every other new case hands its listeners over or exits before it
binds anything.

### CLI cases, new module `crates/spindle-cli/tests/spindle-cli/component_observe.rs`

These launch `grants` of `split-view`, alone (no peer, no binding), with its link listener and
ingress handed over, through `front.rs`'s `artifact` (`:455`), `plan` (`:471`) and `bound` (`:503`).
Its link wait never blocks: no component's events lead to it.

- `a_component_answers_the_four_routes_on_its_ingress`.
  - Setup: `grants` with `--observe`.
  - After: `/__spindle/metrics` answers `200` `text/plain; version=0.0.4`.
    `/__spindle/metrics/families` answers `200` with the family names of
    `ess/fixtures/observe/metrics/families.json`, in its order. `/__spindle/requests` answers
    `200` with `"format": "spindle-requests/1"`, and `/__spindle/topology` `200` with
    `"format": "spindle-topology/1"`.
  - Cost: 1 process, 4 requests.
- `a_scrape_needs_the_ingress_token`.
  - Setup: as above.
  - After: `/__spindle/metrics` without the token answers `401`. With the token and a `Host` that
    is neither `127.0.0.1:<port>` nor `localhost:<port>`, it answers `403`.
  - Cost: 1 process, 2 requests.
- `a_trusting_component_needs_the_proxy_secret_for_a_scrape`.
  - Setup: `grants` with `--observe --trusted-caller-header Spindle-Caller --trusted-caller-secret
    <FILE>`, the file in the case's directory.
  - After: `/__spindle/metrics` with the token and without `Spindle-Proxy-Secret` answers `403`
    `{"refused": "not granted", "actor": null}`; with the token and the secret it answers `200`.
  - Cost: 1 process, 2 requests.
- `the_observe_flags_take_effect_on_a_component`.
  - Setup: `grants` with `--observe --observe-requests 5 --observe-series aggregated`.
  - After: the scrape holds `spindle_metrics_series_mode{mode="aggregated"} 1`, and
    `/__spindle/requests` answers `"capacity": 5` (`observe.rs:908`).
  - Cost: 1 process, 2 requests.
  - It replaces the three rows `a_served_flag_with_component_is_refused` loses
    (`run_component.rs:1039-1041`).

The next four start `notes` (`crates/spindle-control/tests/fixtures/notes`) with `SPINDLE_LISTEN`
and every variable but the one under test set. Each process exits before it binds anything.

- `observe_listen_is_needed_without_an_ingress`.
  - Setup: `run --component shelf --observe`, with the token set and no `--observe-listen`.
  - After: it exits 1 before its listening line, naming `--observe-listen` and `shelf`.
  - Cost: 1 process that ends before it listens.
- `observe_listen_is_refused_beside_an_ingress`.
  - Setup: `run --component pad --observe --observe-listen 127.0.0.1:1`, with its ingress, token
    and `SPINDLE_PEER_SHELF` set.
  - After: it exits 1 before its listening line, naming `--observe-listen` and `pad`'s ingress.
  - Cost: 1 process that ends before it listens.
- `observe_listen_off_loopback_is_refused`.
  - Setup: `run --component shelf --observe --observe-listen 0.0.0.0:1`, with the token set.
  - After: it exits 1 before its listening line, naming the address. The token is set and the
    loopback check runs before the token check (D2), so only the address can fail it.
  - Cost: 1 process that ends before it listens.
- `observe_listen_needs_the_token_setting`.
  - Setup: `run --component shelf --observe --observe-listen 127.0.0.1:1`, without
    `SPINDLE_SETTING_INGRESS_TOKEN`.
  - After: it exits 1 before its listening line, naming `SPINDLE_SETTING_INGRESS_TOKEN`.
  - Cost: 1 process that ends before it listens.

### CLI cases in `crates/spindle-cli/tests/spindle-cli/run_component.rs`

- `each_component_process_counts_only_its_commands` (place 7).
  - Setup: `notes`, `pad` with its ingress and `--observe`, and `shelf` with
    `--observe --observe-listen` at the case's held address, both launched as
    `a_second_specification_runs_split` launches them (`:625-650`). One `WriteNote` is sent to
    `pad`'s ingress.
  - After: `pad`'s `spindle_commands_total` samples are exactly one series, `notes.pad.WriteNote`,
    at 1. `shelf`'s are exactly one series, `notes.shelf.ShelveNote`, at 1.
  - Cost: 2 processes, 1 command, 2 scrapes.
- `the_observe_listener_needs_the_token` (place 8).
  - Setup: `shelf` of `notes` alone, with `--observe --observe-listen` at the case's held address
    and the token set. No `pad` runs, so `shelf` waits for its link; its guard answers meanwhile.
  - After: `/__spindle/metrics` at that address without the token answers `401`, and with the
    token and a foreign `Host` `403`.
  - Cost: 1 process, 2 requests.
- `the_observe_listener_routes_no_operation` (place 9).
  - Setup: as above.
  - After: with the token, `POST` of `notes.shelf.ShelveNote`'s derived route and of
    `notes.pad.WriteNote`'s derived route, each path taken from the `route` helper
    (`run_component.rs:243-265`) for its own component, answer `404`, and so does
    `GET /api/model`. ESS derives a command's route as `POST /<domain>/commands/<command>` for an
    in-process component too (`website/docs/concepts/capabilities.md:168-172`), so a listener
    whose surface listed `shelf` (`surface.rs:1762-1768`) would answer `ShelveNote`'s path with
    something other than `404`, and this case would fail. The listener answers an unrouted path
    itself, before anything is handed to the host (`listener.rs:1241-1255`), so no link is needed.
  - Cost: 1 process, 3 requests.
- `each_rally_process_answers_the_four_routes` (place 10).
  - Setup: rally as three `run --component` processes, launched as
    `rally_split_matches_one_process` launches them, the table with `--observe` on its ingress and
    each player with `--observe --observe-listen` at a held address. No command is sent.
  - After: each process answers the four routes `200` as in the first case, once linked. Its
    topology holds the `command` nodes of its own domain and none of another: the table's
    `rally.table.OpenMatch`, `Tick` and `MovePaddle`; each player's own `ObserveBall` alone.
  - Cost: 3 processes, 12 requests.
  - Budget: one deadline, `START_WITHIN`, for the starts, the links and every request, and
    `const _: () = assert!(START_WITHIN.as_secs() + 3 * DROP_GRACE.as_secs() < KILL.as_secs())`,
    as `:46-84` assert theirs.
- `the_split_counts_add_up` (place 11, D7 A).
  - Setup: as above, and beside them a served `run --observe` of rally (`served_rally`,
    `:376-409`, given the flag). `OpenMatch` and 4 `Tick`s are sent to both, each answered before
    the next.
  - After: the set of `(command, outcome)` series of `spindle_commands_total` over the three split
    scrapes equals the one process's, and each series' split samples sum to its one-process
    sample. Each of the three processes has at least one series.
  - Cost: 4 processes, 5 commands to each run, 4 scrapes.
  - Budget: one deadline, `START_WITHIN`, for the four starts, the links, the ten commands and
    the four scrapes; no stop is awaited, the guards kill. A budget assertion of
    `START_WITHIN + 3 * DROP_GRACE < KILL`, the served run's `Guard` killing at once.
- `a_component_without_an_ingress_counts_its_external_answers` (place 12, D6 A).
  - Setup: `adversary-served-cascade` on `laptop-processes.toml`: `desk` with its ingress, and
    `audit` (reached in process only, `system.yaml:21-32`) with `--answer-default --observe
    --observe-listen` at a held address. One `relay.desk.Take` is sent to `desk`; its binding
    `audit-taken` invokes `relay.audit.Audit`, whose outcome `rejected` asks an external cause
    (`domains/audit.yaml:22-24`).
  - After: `audit`'s scrape holds
    `spindle_external_causes_total{command="relay.audit.Audit",outcome="rejected",source="default"}`
    at 1, and its topology's `asks` edge from `command:relay.audit.Audit` counts 1.
  - Under D6 B this case fails too: no series is written.
  - Cost: 2 processes, 1 command, 2 requests.

### CLI case in `crates/spindle-cli/tests/spindle-cli/component_observe.rs`, external answers

- `a_component_counts_its_external_answers` (D6 A).
  - Setup: `probe` of `served-http-cause` (`crates/spindle-cli/tests/fixtures/served-http-cause`,
    one component, reached over the network, no peer) on `examples/environments/laptop-processes.toml`,
    which binds `channel` to `tcp` and `external.*` to `operator-prompt` (`:12`, `:16`), with
    `--answer-default --observe`. It is launched as the `grants` cases launch theirs, its link
    listener and ingress handed over (`front.rs` `artifact` `:455`, `plan` `:471`, `bound` `:503`),
    not through `split_causes.rs`'s `split`, which gives the child a port picked and let go
    (`split_causes.rs:334-339`, `:343-353`). One `probe.approval.Ask` is sent.
  - After: the command answers `not-approved`, as `run_component_answers_by_default` expects
    (`split_causes.rs:384-395`). Its scrape holds
    `spindle_external_causes_total{command="probe.approval.Ask",outcome="approved",source="default"}`
    at 1. The `outcome` label names the outcome whose cause was asked, not the outcome taken
    (`ExternalAnswer::outcome`, `crates/spindle-ingress/src/observe.rs:308-317`); the fixture's
    external outcome is `approved` (`served-http-cause/domains/approval.yaml:27`).
  - Under D6 B this case fails too: no series is written.
  - Cost: 1 process, 1 command, 1 scrape.

### Ingress case in `crates/spindle-ingress/tests/spindle-ingress/topology.rs`

- `a_split_host_topology_holds_its_own_component` (D4 A).
  - Setup: two `Host::component` hosts of `notes`, read as `../spindle-control/tests/fixtures/notes`:
    `pad` and `shelf`, on memory stores with `channel = ["tcp"]`, nothing linked, each behind an
    observing surface. `GET /__spindle/topology` goes through `spindle_ingress::route`, as `:50-63`
    does.
  - After, for `pad`: the nodes hold `command:notes.pad.WriteNote`, `event:notes.pad.NoteWritten`
    and `binding:shelve-note`, and no node of the domain `notes.shelf`. The edges hold `carries`
    from `event:notes.pad.NoteWritten` to `binding:shelve-note` and no edge naming a left-out node.
  - After, for `shelf`: the nodes hold `command:notes.shelf.ShelveNote` and `binding:shelve-note`,
    and no node of `notes.pad`. The edges hold `invokes` from `binding:shelve-note` to
    `command:notes.shelf.ShelveNote`.
  - Before: both graphs hold every node of both domains (`topology.rs:128-170`).
  - Cost: no process; two in-memory hosts.

### Host case in `crates/spindle-host/tests/spindle-host/admission_durations.rs`

- `a_component_host_times_its_own_admission` (D8 A).
  - Setup: `Host::component` of rally's `rally-table` on `laptop-processes.toml`.
  - After: `reader().admission_durations()` holds exactly one entry, `rally-table`, above zero.
  - Before: it is empty (`host/component.rs:590`).
  - Cost: no process; one host.

### Unchanged and passing (guards)

- `a_host_opened_or_supplied_reports_no_admission_durations`
  (`crates/spindle-host/tests/spindle-host/admission_durations.rs:65`): `Host::new` and
  `Host::supplied` still time nothing.
- `crates/spindle-cli/tests/spindle-cli/topology.rs` and
  `crates/spindle-ingress/tests/spindle-ingress/topology.rs`'s existing case: one process's
  topology, compared with `ess/fixtures/observe/topology/tasks.json` where it is.
- `crates/spindle-cli/tests/spindle-cli/observe.rs`: every served `--observe` case.
- `a_host_flag_with_front_is_refused` (`crates/spindle-cli/tests/spindle-cli/front.rs:1245`), its
  observe rows (`:1239-1241`) kept: the front still refuses them.
- `a_served_flag_with_component_is_refused` with its other rows; `rally_split_matches_one_process`;
  `split_view.rs` (its `not served` lines still come before the listening line); `split_causes.rs`.

### Other checks

- `task docs-check` passes with `website/docs/reference/cli.md` regenerated.
  `cargo clippy --workspace --all-targets -- -D warnings` passes.
- The report names each new case's measured time, and any case over 5 s by name.

## Scope

Every line reference is read at 6d220ff56. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong).

### Files the change lands on

Code:

- `crates/spindle-cli/src/cli.rs`. Cited.
- `crates/spindle-cli/src/main.rs`. Cited.
- `crates/spindle-cli/src/component.rs`. Cited.
- `crates/spindle-ingress/src/observe/topology.rs`. Cited.
- `crates/spindle-host/src/host/component.rs`. Cited.
- `crates/spindle-host/src/host/reader.rs` (the doc of `admission_durations`). Cited.
- `crates/spindle-host/src/host.rs` (the docs of `durations`, `:524`, `:971`). Cited.

Tests:

- `crates/spindle-cli/tests/spindle-cli/component_observe.rs` (new) and
  `crates/spindle-cli/tests/spindle-cli/main.rs` (its `mod` line, beside `:85`). Inferred name.
- `crates/spindle-cli/tests/spindle-cli/run_component.rs`. Cited.
- `crates/spindle-ingress/tests/spindle-ingress/topology.rs`. Cited.
- `crates/spindle-host/tests/spindle-host/admission_durations.rs`. Cited.

Documents:

- `website/docs/concepts/observe.md`. Cited.
- `website/docs/examples/rally.md`. Cited.
- `docs/design/observe.md`. Cited.
- `AGENTS.md`. Cited.
- `CHANGELOG.md`. Cited.
- `website/docs/reference/cli.md`, generated. Cited.

No fixture is added or changed: `split-view`, `notes`, rally, `adversary-served-cascade` and
`served-http-cause` are read as they are.

### Details

- **`cli.rs`:** cited.
  - `RunComponent::component` (`:1354-1384`) drops `observe`, `observe_requests` and
    `observe_series` from its conflicts (`:1373-1375`). Its doc (`:1346-1353`) names them as taken.
  - A new field `observe_listen: Option<SocketAddr>` in `RunComponent` (`:1345-1434`), with clap
    `requires` on `component` and `observe` (D2).
  - The run help's `--component` paragraph (`:341-402`) and the docs of `--observe`,
    `--observe-requests` and `--observe-series` (`:640-690`, "Only where `run` serves HTTP" at
    `:656`) name the component process.
  - `--front`'s conflicts (`:1405-1423`) do not change.
- **`main.rs`:** the `--component` arm (`:279-311`) passes the three observe flags and
  `observe_listen` into `Linking`. Cited.
- **`component.rs`:** cited.
  - `Linking` (`:34-52`) gains what to observe: capacity, series mode and the listen address.
  - `admit` (`:233-356`) builds the one observed surface before `Host::component_supplied`
    (`:323-325`) and hands its recorder to `answered` (`:193-218`), which passes it to `deciding`
    (`:217`) (D6). `Admitted` (`:122-132`) carries the surface to `link`.
  - `run` (`:417-474`) adds the D2 checks beside `:430-449`, before `link` (`:451`).
  - `ingress` (`:731-798`) is split: the surface and the `not served` lines (`:755-781`) move to
    `admit`; the binding (`:783-796`) stays, and binds the observe-only surface where the
    component has no ingress (D2, D3).
  - `Ingress` (`:492-507`), `link` (`:514-606`), `step` (`:610-616`) and `serve` (`:809-821`)
    serve the listener they hold as today. Inferred: no change beyond what `ingress` returns.
- **`topology.rs`:** cited.
  - `topology` (`:112-275`) leaves out what D4 A names: the domain loops (`:128-170`), the
    `asks`/`emits` loops (`:172-205`) and the binding loops (`:207-245`).
  - The module doc (`:1-23`) names the rule.
- **`spindle-host`:** cited.
  - `open_component` (`host/component.rs:557-614`) times the admission at `:566-579` and passes
    the duration at `:590` (D8). Inferred: it takes `Instant` as `admission.rs` does, which the
    wasm builds already compile.
  - The docs at `reader.rs:148-152`, `host.rs:524` and `host.rs:971` name the component host.
- **Tests:**
  - `component_observe.rs` uses `front.rs`'s `pub(super)` helpers (`artifact` `:455`, `plan`
    `:471`, `bound` `:503`, `Guard` `:187`, `spindle` `:198`, `TOKEN` `:46`, `START_WITHIN`
    `:28`). `split_view.rs` is not touched: its `grants` launcher (`:105-145`) is copied, not
    shared. Cited.
  - `run_component.rs`: the three rows `:1039-1041` go; `CASES` (`:117-124`) gains six names;
    `served_rally` (`:376-409`) and `artifact` (`:182-192`) take extra flags; one budget
    assertion per new multi-process case beside `:46-84`. Cited.
  - `split_causes.rs` is not touched: the external-answer case lives in `component_observe.rs`,
    which hands the ingress over. It may call `split_causes.rs`'s `pub(super)` `ask` (`:123`).
    Cited.
  - The ingress case reads `notes` from `spindle-control`'s fixtures, as `split_views.rs:20-26`
    reads `spindle-cli`'s. Inferred: that `Host::component` opens on memory stores with nothing
    linked.
  - `admission_durations.rs`: the new case beside `:65`. Cited.
- **Documents:**
  - `website/docs/concepts/observe.md`: a paragraph after § "A served run's metrics and request
    log" (`:40-48`) on a component process: the four routes, on the ingress or
    `--observe-listen`, the token, its own counts and topology; the admission row (`:72`) names a
    component process. Cited.
  - `website/docs/examples/rally.md:124-138`: the sentence on flags refused with `--component`
    (`:137-138`) no longer counts the observe flags; one sentence on scraping each process. Cited.
  - `docs/design/observe.md` § 10 (`:303-308`): a component process answers the routes. The
    topology rule (`:443-452`) names D4. Cited.
  - `AGENTS.md`: the `crates/spindle-cli/` row (`:40`: `--component` takes `--observe`,
    `--observe-listen`), the `crates/spindle-ingress/` row (`:38`: the topology of a host that
    runs part of the specification) and the `crates/spindle-host/` row (`:32`: a component host
    times its admission). Cited.
  - `CHANGELOG.md`: one entry under `## [Unreleased]` (`:7`), `### Added` (`:9`). Cited.
  - `website/docs/reference/cli.md`: regenerated by `task docs-generate`. Cited.
- **Read only:** cited.
  - `crates/spindle-ingress/src/observe.rs` (`:300-330`, `:1390-1499`), `router.rs` (`:487-495`),
    `listener.rs` (`:462-530`, `:1144-1151`, `:1172-1263`), `surface.rs` (`:1811-1836`),
    `observe/metrics.rs` (`:800-838`).
  - `crates/spindle-host/src/admission.rs` (`:62-130`), `host/reader.rs` (`:145-211`).
  - `crates/spindle-cli/src/serve.rs` (`:524-530`, `:573-576`), `decisions.rs` (`:138-150`).
- **Not touched:** cited.
  - `crates/spindle-cli/src/front.rs`, and the front's reserved routes (epic `:129`).
  - `crates/spindle-control`: `deploy` passes no new flag (D5 A).
  - `ess/domains/observe.yaml`, the generated observe types and every `ess/fixtures/observe/`
    fixture (D4 A).
  - Every test fixture.
  - `Cargo.toml` and `Cargo.lock`.
  - `.engineering/planning/`.
- **Would collide with:**
  - `story:trace-crosses-processes` (draft): it depends on this story (the coordinator records the
    edge) and reads rally's in-process players through `--observe-listen` (D2). It scopes
    `crates/spindle-cli/tests/spindle-cli` and would add to `run_component.rs`'s `CASES` after
    this story's places. Cited.
  - `story:kubernetes-scrape-marks` (draft, `epic:kubernetes-target`): it depends on this story
    and annotates "the metrics listener". D1 and D2 decide which port that is. Its scraper reaches
    a pod off loopback, which these guarded listeners refuse (`component.rs:744-746`;
    `listener.rs:513-526`). That is that story's to settle. Cited.
  - `story:kubernetes-render` (draft): it edits `cli.rs` and `main.rs` for `Render`. This story
    edits `RunComponent` and the `--component` arm. Low. Cited.
  - `story:request-span-tree` and `story:otlp-trace-export` (drafts): `cli.rs` (`run`'s flags),
    `observe.rs`, `metrics.rs`, `serve.rs`. Different parts of `cli.rs`; whichever adds
    `--observe-traces` decides whether `--component` takes it. Low. Inferred.
  - `story:telemetry-frame-capacity` (draft): another section of
    `website/docs/concepts/observe.md`. Low. Cited.
  - `story:cross-component-view-refused` (delivered in wave 56): this story moves its reaching
    surface and its `not served` lines from `ingress` to `admit` (`component.rs:755-781`), keeping
    what they print and when. Cited.
- **Not in this story:**
  - The front's reserved routes (epic `:129`).
  - `deploy` turning observe on for its instances (D5 A).
  - The panel on a component: an observing surface without a page answers `GET /__spindle/ui`
    `503` (`observe.rs:1567-1568`).
  - Answering a scrape beside the component's thread: a guarded listener has no reader, so a
    scrape waits behind a command or an external call.
  - A scrape off loopback.
  - Traces across processes (`story:trace-crosses-processes`).
- **Confidence:**
  - High for D1: the routes reach the host through code a served run already uses.
  - Medium:
    - that a surface of no component routes nothing (D2);
    - that the summed counts are exact after each answered command, inferred from
      `rally_split_matches_one_process`;
    - that `adversary-served-cascade`'s `Take` settles `Audit` before it is answered, as every
      split command settles (`cli.rs:366-368`).
  - Low: the times of the two rally cases, which no run has measured; they start three and four
    processes, as the delivered rally cases do.

## Delivered

Wave 57, unit U1, merged into wave/57 at 00f87fe01 (unit fba5d459b, adversary cases 4bee21a16 merged at 276b80caf, round 2 fddebc1cc). A process of `run --component` takes `--observe`, `--observe-requests` and `--observe-series`, which exited 2 beside `--component` before, and answers `/__spindle/metrics`, `/__spindle/metrics/families`, `/__spindle/requests` and `/__spindle/topology` for its own component. A component reached over the network answers them on its ingress, behind the ingress's token and `Host` check and, where it trusts a front, the proxy's secret. A component reached in process only answers them on `--observe-listen <ADDR>`, a loopback listener guarded by `ingress_token` that routes no command, view or console route; its listening line names the bound address in `"observing"`. Its metrics count only its own commands and its external answers, through one recorder shared by the decider and the surface; its topology holds only its own component's domains, commands, bindings and edges; its host times its own admission in `spindle_admission_duration_seconds`. A one-process `run` and `deploy` answer as before.

The adversary found one red case (F1): an in-process component given the `ingress` setting and `--observe-listen` started without binding the observe address. Round 2 refuses that combination at start, exit 1 naming `--observe-listen` and `SPINDLE_SETTING_INGRESS`, and `surfaced` and `observed_where` read one check. Round 2 also names the observe address in the listening line (F4). The adversary's other cases pin the order of the four start checks (F3) and a rally topology that keeps only its own component's bindings, which a mutant the unit's suite let through fails (F2).

Changed from the plan, during the wave:

- The `not served` lines are printed when the ingress binds, as before, and still come before the listening line.
- `--observe-listen` beside the ingress setting is refused at start (round 2, F1), which D2 left implicit.
- `README.md` gains one paragraph, as `AGENTS.md` asks.
- The workspace test count rose from 2860 to 2884 in the unit; the wave's count is taken once on the integration commit after U2 merges.
