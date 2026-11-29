---
format: aep.planning-md/3
id: story:periodic-bindings-in-run
kind: story
status: implemented
title: run and run --component fire the periodic bindings they host
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: inferred
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: inferred
  path: crates/spindle-cli/src/ticks.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/adversary-w46-u1/domains/clock.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/adversary-w46-u1/system.yaml
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli
- confidence: inferred
  path: crates/spindle-control/tests
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: website/data/status.json
- confidence: inferred
  path: website/docs/examples/rally.md
- confidence: inferred
  path: website/docs/reference/cli.md
- confidence: cited
  path: website/docs/status.md
revision: 16
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T15:49:26Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T15:49:26Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T17:21:00Z", actor: "human:operator", revision: 16, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# run and run --component fire the periodic bindings they host

## Outcome

A served `run` and `run --component` start each periodic binding the process hosts on the wall
clock, as `play --component` does for rally today (`crates/spindle-cli/src/component.rs:388-418`).
The host context fields a periodic binding needs (rally's `match_id`,
`examples/rally/ess/components.yaml:64-66`) come from a setting both forms read, not from a
rally-only flag. Pending ticks are not persisted (`epic:split-run`, ESS's `lifetime:
host_instance`). Lines are read at aeab6df53 (`wave/45`).

## Why

`run` fires no periodic binding (`crates/spindle-cli/src/cli.rs:698-699`), and wave 45's
`story:run-one-component` D1 keeps `run --component` the same, because the host context fields
come only from `play --match-id`. `story:deploy-launches-any-model` switches `deploy` from
`play --component`, which starts periodic bindings, to `run --component`; without this story that
switch would stop every periodic binding of a deployed run. Filed by the coordinator on
2026-11-29 from wave 45's plan critics (scope, round 1).

## Decisions

- D1: each host context field a periodic binding needs is read from the setting
  `host_context_<field>`, that is the variable `SPINDLE_SETTING_HOST_CONTEXT_<FIELD>`
  (`crates/spindle-target/src/process.rs:47-57` names it), the way both run forms read settings
  (`crates/spindle-cli/src/database.rs:100-110`). The name is snake_case like `database_url` and
  `ingress_token`; a dotted name would load as a nested table from a placement's `settings`
  (`crates/spindle-control/src/placement.rs:75`). An empty value counts as unset, as
  `database.rs:107` does. Each field's name and type come from the binding's host contract
  (`context_fields`, each with `name` and `type`; `crates/spindle-host/src/host.rs:1386-1393` reads
  the names). A field's type resolves through newtypes and aliases to its base type, so rally's
  `rally.table.MatchId` (`examples/rally/ess/components.yaml:66`), a newtype of `String`
  (`examples/rally/ess/domains/table.yaml:12-14`), counts as `String`. A field whose base type is
  `String` takes the value as given; any other base type parses it as JSON. A value that does not
  parse is treated as D2's missing field, its line naming the parse error.
- D2: a periodic binding with a field that has no setting is not started. One line on stderr
  names the binding, the field and the variable; the run goes on. So
  `rally_split_matches_one_process` (`crates/spindle-cli/tests/spindle-cli/run_component.rs:395-399`)
  stays true without the setting.
- D3: one tick driver in a new `crates/spindle-cli/src/ticks.rs`, used by the three loops that
  fire periodic bindings, so they cannot drift apart:
  - `contexts(ir, lookup) -> Vec<(binding, Result<Context, Missing>)>`: per periodic binding of
    the IR, its context (one JSON object of its fields) or what is missing (D1, D2); the IR and the
    lookup are given, so it runs without a host or the environment;
  - `start(host, binding, context)` starts one binding (`Host::start`, `host.rs:2346`); a run
    starts each binding whose context is `Ok` and writes D2's line for each `Missing`;
  - `due(host, now) -> Result<Option<Report>>`: when `Host::next_deadline` (`:2376`) is at or
    before `now`, `Host::advance` (`:2390`) and its report; `None` otherwise. `now` comes from
    the clock the loop built its host with (`Scaled` in `play`, `component.rs:158`, `:415`; the
    wall clock in `run`), as `play --component`'s check does today (`:413-416`); `Host` exposes
    no clock, so `spindle-host` does not change;
  - `wait(host, now, poll) -> Duration`: the smaller of `poll` and the time from `now` to the
    next deadline, for the wall-clock loops only (the served run and `run --component`, whose
    `now` is `Instant::now()`, the wall clock their hosts are built with, `serve.rs:551`); `play`
    keeps its `Scaled` clock and its own pacing;
  - `field_value(ir, type, raw) -> Result<Value>`: D1's parse of one value by its field type,
    resolved through the IR.
  The served run and `run --component` build their contexts with `contexts`; `play --component`
  keeps its context from `--match-id` (`crates/spindle-cli/src/component.rs:396-399`), calls
  `start` after `OpenMatch` (`:388-401`) and replaces its own due check (`:413-418`) with `due`,
  still printing `MatchState` after a tick ran (`:417-425`). The served loop calls `due` once per
  turn and waits `wait(host, Instant::now(), SIGNAL_POLL)` (`crates/spindle-cli/src/serve.rs:711-717`,
  `main.rs:572`). Single-process `play` (`main.rs:471-497`) does not change.
- D4: `run --component` starts its bindings once every link is up (`component.rs:219-222`). The
  served run starts them once its host opens (`serve.rs:557`); a standby run opens its host only
  when it leads (`:524-555`), so only the leader ticks.
- D5: a run with `--stdin`, `--scenario` or `--clock` starts no binding: the start decision is one
  pure function of the run's mode (`ticks::starts_bindings`). While a run drains after a signal,
  the loop takes no new work and calls no `due` (`serve.rs:665-667`). A reset keeps the bindings
  (`host.rs:1921`).
- D6: what a tick's report prints. `run --component` prints a tick as it prints any command: a
  tick that ran is one JSON line on stdout with `"cause":"tick"` (`component.rs:574`), a refused
  one goes to stderr as every refusal does (`component.rs:594-602`, `host.rs:273-278`). The served
  run prints nothing for a tick that ran (its effect shows in the views and metrics) and one
  stderr line for a refused one, naming the binding and the refusal. Rally ticks before any
  `OpenMatch` are refused `no-such-match` (`examples/rally/ess/domains/table.yaml:145-151`) and
  reach stderr so; they are not suppressed.
- D7: the help of `run` loses the sentence "No periodic binding fires." of `--component`
  (`crates/spindle-cli/src/cli.rs:321`) and names the setting `host_context_<field>`; the
  sentences of `--stdin` (`:354`) and `--clock` (`:698-699`) that they fire no periodic binding
  stay. `website/docs/examples/rally.md:124-131` says that `run --component` fires the table's
  `tick` with `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID` set.
- D8: not tested end to end, by choice: `spindle_timer_pending_ticks` (it reads 1 only between a
  deadline and the turn that runs it, `crates/spindle-ingress/src/observe/metrics.rs:961-962`;
  `story:queue-families`' `a_pending_tick_is_shown` covers its value); a standby run's ticks (D4,
  needs two runs on one PostgreSQL database; the start sits after the host opens); the drain and
  the reset (D5, the loop's existing structure).

## Acceptance

- `ticks::a_context_is_read_from_settings` (pure, on rally's IR from `examples/rally`): a lookup
  that gives `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID=m1` yields `tick` with `{"match_id":"m1"}`; an
  empty value or none yields `tick` with a `Missing` that names `tick`, `match_id` and the
  variable.
- `ticks::a_newtype_of_string_takes_the_value_as_given` (pure, rally's IR): `field_value` on
  `rally.table.MatchId` and `m1` gives `"m1"`.
- `ticks::a_value_is_parsed_by_its_field_type` (pure, on `field_value`): `String` and `m1` give
  `"m1"`; `Integer` and `3` give `3`; `Integer` and `three` give an error naming the parse.
- `ticks::the_wait_ends_at_the_next_deadline` (pure): `wait` is the smaller of the poll and the
  time to the next deadline, and 0 once the deadline has passed.
- `ticks::only_a_wall_clock_run_starts_bindings` (pure): `starts_bindings` is true for a served
  run and `run --component`, false for `--stdin`, `--scenario` and `--clock`.
- `a_placement_setting_names_the_context_variable` (`crates/spindle-control/tests`): a placement
  document whose instance
  settings hold `host_context_match_id = "m1"` loads, and the launched instance's environment
  holds `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID=m1` (`process.rs:438-445`).
- `a_served_run_ticks_rally`: a served `run` of rally with `laptop.toml` and the setting, sent one
  `OpenMatch` and no `Tick`: within 5 s `MatchState.state` is no longer `Serving`.
- `run_component_ticks_rally`: three `run --component` processes with `laptop-processes.toml`, the
  setting given to the table only, sent one `OpenMatch` at the table's ingress: within 5 s the
  table prints on stdout a line with `"cause":"tick"` (a tick that ran) after `OpenMatch`, and
  `MatchState` moves.
- `a_missing_context_field_is_named`: a served run of rally without the setting writes one stderr
  line naming `tick`, `match_id` and the variable, and `MatchState` stays `Serving` 2.5 s after
  `OpenMatch`.
- `a_stepped_clock_fires_no_tick`: `run --clock` of rally with the setting, sent `OpenMatch`, the
  clock moved 10 s forward through `POST /api/clock`, then 2.5 s of real time: `MatchState` stays
  `Serving`.
- `the_run_help_names_the_context_setting`: `run --help` names `host_context_<field>`, its
  `--component` text no longer says "No periodic binding fires.", and its `--stdin` and
  `--clock` texts still say they fire none.
- `the_rally_page_names_the_context_setting`: `website/docs/examples/rally.md` names
  `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID` and no longer says `run --component` fires no periodic
  binding.
- `rally_split_matches_one_process` and the `play --component` cases in `processes.rs` pass
  unchanged.
- `task docs-check` passes with the regenerated `website/docs/reference/cli.md`.
- Each case is pure or loopback only and ends within 60 s.

## Scope

Derived 2026-11-29 by one scoping pass at aeab6df53 (`wave/45`). Every line is **cited** (read from
the story or the tree) or **inferred**.

- Primary surface: `crates/spindle-cli`, the start and the tick loop of the served `run` and of
  `run --component` — cited
- `crates/spindle-cli/src/component.rs`: `run` `:192-233`, its loop `:225-231`; `played` start
  `:388-401`, due check `:413-418` — cited
- `crates/spindle-cli/src/serve.rs`: host opened `:557`, after standby `:524-555`; loop
  `:674-717`, wait `:711-717` — cited
- `crates/spindle-cli/src/cli.rs` `:321`, `:354`, `:698-699`: the help says no periodic binding
  fires — cited
- `crates/spindle-cli/src/ticks.rs` (new: the shared tick driver), `crates/spindle-cli/src/main.rs`
  (`mod` line) — inferred
- `crates/spindle-control/src/placement.rs:75`, `crates/spindle-target/src/process.rs:438-445`:
  read by the placement case in `crates/spindle-control/tests`,
  not changed — cited
- Read, not changed: `Host::periodic` `host.rs:2229`, `Host::start` `:2346`,
  `Host::next_deadline` `:2376`, `Host::advance` `:2390` — cited
- Tests: `crates/spindle-cli/tests/spindle-cli/run_component.rs`, one new module under
  `tests/spindle-cli` — inferred
- Documents: `website/docs/reference/cli.md` (generated), `website/docs/examples/rally.md:124-131`,
  `CHANGELOG.md` — inferred; `website/docs/concepts/environment-and-admission.md:497` describes the
  Node export, whose host fires no periodic binding, and is not touched — cited
- Not touched: `crates/spindle-host`, `crates/spindle-timer`, `crates/spindle-ingress` — inferred
- In a `run --component` process `Host::component` keeps only the periodic bindings of the hosted
  component (`host.rs:1359-1361`), so each process starts only its own — cited
- Would collide with: `story:run-component-answers-external-causes` (`component.rs:70-91`) and
  `story:deploy-launches-any-model` (`component.rs`, depends on this story); wave 44 U3 shares only
  `CHANGELOG.md` and `AGENTS.md` — cited

## Delivered

Wave 46, unit U1, merged into wave/46 at 84312db85 (unit 140e7b7ae, adversary merge 3a8296f20 of d38d5d3db, round 2 6a4484d8e and 8962ff125). The adversary's red cases: a binding missing two context fields named only the first; `field_value` took any JSON for a non-String field (`true` for an Integer); a refused tick filled the dead-letter store once a second.

Changed from the plan, during the wave:

- D2: one stderr line per binding names each field without a value, each with its variable (`ticks::Missing` holds `fields`).
- D1: a value is checked against its field's type through `spindle_kernel::admits`, as a command's input is; a value of another type counts as unset, its line naming the type.
- D3: `ticks::wait` takes the next deadline (`Option<Instant>`), not the host, so its case stays pure; extra helpers `start_hosted`, `NotStarted`, `environment`, `Mode::of`.
- D6: a tick turn prints its escalated and unkept commands as a request turn does (`serve::not_taken`).
- A refused tick is still kept as a dead letter, as `website/docs/concepts/components-and-bindings.md` says and spindle-host's `adv_w31_u8` case asserts; the adversary's case asserts that contract. Whether refused ticks should fill the store is a later story.
- `README.md` and the status page (`crates/spindle-docs/src/status.rs`, regenerated) lost the sentence that no `run` fires a periodic binding; `website/docs/examples/rally.md` says a split run with the setting ticks on its own clock.
- Not taken: `Host::run_due` stops at the first failing tick (pre-existing), and the served loop's seed step prints its escalations on the next request (pre-existing).
