---
format: aep.planning-md/3
id: story:periodic-bindings-in-run
kind: story
status: draft
title: run and run --component fire the periodic bindings they host
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
scope:
- confidence: inferred
  path: CHANGELOG.md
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
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli
- confidence: inferred
  path: website/docs/concepts/environment-and-admission.md
- confidence: inferred
  path: website/docs/examples/rally.md
- confidence: inferred
  path: website/docs/reference/cli.md
revision: 4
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
  `host_context.<field>`, that is the variable `SPINDLE_SETTING_HOST_CONTEXT_<FIELD>`, the way both
  run forms read settings (`crates/spindle-cli/src/database.rs:5`, `:103`); a placement's instance
  settings become these variables (`crates/spindle-target/src/process.rs:438-445`). The prefix keeps
  the fields apart from the reserved settings `ingress` and `ingress_token`
  (`crates/spindle-control/src/control.rs:302-308`). The field names come from the IR
  (`Host::ir`, `crates/spindle-host/src/host.rs:1390-1396`); each value is read as a JSON string,
  as `--match-id` is (`component.rs:397`).
- D2: a periodic binding with a field that has no setting is not started. One line on stderr
  names the binding, the field and the variable; the run goes on. So
  `rally_split_matches_one_process` (`crates/spindle-cli/tests/spindle-cli/run_component.rs:395-399`)
  stays true without the setting.
- D3: one tick driver in a new `crates/spindle-cli/src/ticks.rs`: `start(host)` (D1, D2) and
  `due(host, now)`, which advances the host when `Host::next_deadline` (`host.rs:2376`) is due
  (`Host::advance`, `:2393`). `run --component` calls `due` in its loop (`component.rs:225-231`)
  and prints its report as other commands (`:574`); `play --component` replaces its own due check
  (`:413-418`) with `due` and keeps its start after `OpenMatch` with `--match-id` (`:388-401`). The
  served loop calls `due` once per turn and waits at most until the next deadline, not the whole
  50 ms `SIGNAL_POLL` (`crates/spindle-cli/src/serve.rs:711-717`, `main.rs:572`). Single-process
  `play` (`main.rs:471-497`) does not change.
- D4: `run --component` starts its bindings once every link is up (`component.rs:219-222`), as
  `play --component` does (`:374-401`). The served run starts them once its host opens
  (`serve.rs:557`); a standby run opens its host only when it leads (`:524-555`), so only the
  leader ticks.
- D5: `--stdin`, `--scenario` and `--clock` start no binding (`cli.rs:354`, `:698-699` say so for
  those forms after this story). While a run drains after a signal no tick runs
  (`serve.rs:665-667`). A reset keeps the bindings (`host.rs:1921`).
- D6: `spindle_timer_pending_ticks` is not tested end to end here: it reads 1 only between a
  deadline and the turn that runs it (`crates/spindle-ingress/src/observe/metrics.rs:961-962`); its
  value stays covered by `story:queue-families`' `a_pending_tick_is_shown`.
- D7: rally ticks before any `OpenMatch` are refused `no-such-match`
  (`examples/rally/ess/domains/table.yaml:145-151`) and printed as any refused command
  (`component.rs:594-602`); they are not suppressed.

## Acceptance

- `ticks::a_context_is_read_from_settings` (pure): a lookup that gives
  `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID="m1"` yields the context `{"match_id":"m1"}`; without it
  the result names `tick`, `match_id` and the variable.
- `ticks::the_wait_ends_at_the_next_deadline` (pure): the wait is the smaller of the poll and the
  time to the next deadline, and 0 when the deadline has passed.
- `a_served_run_ticks_rally`: a served `run` of rally with `laptop.toml` and the setting, sent one
  `OpenMatch` and no `Tick`: within 5 s `MatchState.state` is no longer `Serving`.
- `run_component_ticks_rally`: three `run --component` processes with `laptop-processes.toml`, the
  setting given to the table only, sent one `OpenMatch` at the table's ingress: within 5 s the
  table prints a line with `"cause":"tick"` and `MatchState` moves.
- `a_missing_context_field_is_named`: a served run of rally without the setting writes one line
  naming `tick`, `match_id` and the variable, and `MatchState` stays `Serving` 2.5 s after
  `OpenMatch`.
- `a_stepped_clock_fires_no_tick`: `run --clock` with the setting, the clock moved 10 s forward
  through `POST /api/clock`: `MatchState` stays `Serving`.
- `rally_split_matches_one_process` and the `play --component` cases in `processes.rs` pass
  unchanged; `task docs-check` passes.
- Each case is loopback only and ends within 60 s.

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
- Read, not changed: `Host::periodic` `host.rs:2229`, `Host::start` `:2346`,
  `Host::next_deadline` `:2376`, `Host::advance` `:2393` — cited
- Tests: `crates/spindle-cli/tests/spindle-cli/run_component.rs`, one new module under
  `tests/spindle-cli` — inferred
- Documents: `website/docs/reference/cli.md` (generated), `website/docs/examples/rally.md:125`,
  `website/docs/concepts/environment-and-admission.md:497`, `CHANGELOG.md` — inferred
- Not touched: `crates/spindle-host`, `crates/spindle-timer`, `crates/spindle-ingress` — inferred
- In a `run --component` process `Host::component` keeps only the periodic bindings of the hosted
  component (`host.rs:1359-1361`), so each process starts only its own — cited
- Would collide with: `story:run-component-answers-external-causes` (`component.rs:70-91`) and
  `story:deploy-launches-any-model` (`component.rs`, depends on this story); wave 44 U3 shares only
  `CHANGELOG.md` and `AGENTS.md` — cited

