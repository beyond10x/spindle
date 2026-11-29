---
format: aep.planning-md/3
id: story:run-one-component
kind: story
status: implemented
title: run --component runs one component of any specification in its own process
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:control-binds-instance-listeners
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli
- confidence: inferred
  path: crates/spindle-control/tests/fixtures/notes
- confidence: cited
  path: crates/spindle-ingress/src/health.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/health.rs
- confidence: cited
  path: crates/spindle-observe-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-observe-api/source.schema.json
- confidence: cited
  path: crates/spindle-observe-api/types-report.json
- confidence: cited
  path: crates/spindle-observe-api/types.rs
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/seed/ready-linking.json
- confidence: cited
  path: ess/generated/jsonschema/.ess-output/state.json
- confidence: cited
  path: ess/generated/jsonschema/schema/types/spindle.observe.Readiness.schema.json
- confidence: cited
  path: ui/src/api/generated/.ess-output/state.json
- confidence: cited
  path: ui/src/api/generated/source.schema.json
- confidence: cited
  path: ui/src/api/generated/types-report.json
- confidence: cited
  path: ui/src/api/generated/types.ts
- confidence: inferred
  path: website/docs/concepts/environment-and-admission.md
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: inferred
  path: website/docs/examples/rally.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T11:56:23Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T11:56:23Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T16:26:09Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
# run --component runs one component of any specification in its own process

## Outcome

`b10x-spindle run <spec> --environment <file> --component <name>` runs one component of any
specification, admitted on its own, its event bindings carried over `channel = tcp`: it listens on
`--listen` for its peers' links and connects to each peer at `SPINDLE_PEER_<COMPONENT>`, through
the same `Host::component` loop (`crates/spindle-host/src/host/component.rs:454`) that
`play --component` uses (`crates/spindle-cli/src/cli.rs:704-779`). It takes the launcher contract
`deploy` gives `play` today (`crates/spindle-cli/src/deploy.rs:56-62`), so that
`story:deploy-launches-any-model` can switch `deploy` to it without undoing wave 44's listener
handover. The rally-only parts of `crates/spindle-cli/src/component.rs` (`:16`, `:22`, `:65-76`,
`:96-98`, `:189-202`, `:218-237`) stay with `play`.

Lines are read at 44615f339 (`unit/w44-listeners`, wave 44's `story:control-binds-instance-listeners`).

## Decisions

- D1: no periodic binding fires in `run --component`, as none fires in `run` (`cli.rs:669-670`).
  Starting one needs host context fields that only `play --match-id` supplies
  (`component.rs:198-201`); that is `story:periodic-bindings-in-run`, for both `run` forms. Rally's ticks are driven as
  `rally.table.Tick` commands over HTTP.
- D2: the ingress follows `play`'s contract: the setting `ingress` (a loopback address) with
  `ingress_token` and the `Host` check (`Listener::serve_guarded`, `component.rs:271`), or the
  listener inherited at `SPINDLE_INGRESS_FD`. A component reached over the network without either
  exits 1 naming `SPINDLE_SETTING_INGRESS`. `crates/spindle-cli/src/serve.rs` does not change.
- D3: every flag of `run` that only a served run uses, and `--scenario`, conflicts with
  `--component` in clap (exit 2).
- D4: one launcher contract with `play --component`: `--component` reads `SPINDLE_COMPONENT`,
  `--listen` reads `SPINDLE_LISTEN`, the link and ingress listeners are taken from
  `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD` when set (`inherited_listener`, `component.rs:280`),
  `--link-within` reads `SPINDLE_SETTING_LINK_WITHIN`, telemetry goes to `SPINDLE_TELEMETRY`
  (`:125-130`), and `[seed]` and `[decisions]` tables are refused as `play` refuses them (`:81-82`).
  The shared set-up moves out of `play` into functions both commands call.
- D5: the second specification is the existing neutral fixture
  `crates/spindle-control/tests/fixtures/notes` (`pad` reached over the network, `shelf` in
  process, binding `shelve-note`), read in place.
- D6: `--state` is refused with `--component`; the component's store lives in a temporary
  directory, as in `play` (`component.rs:83`). Durable split state is
  `story:committed-events-survive-restart`'s.
- D7: when a peer's link closes, the process exits 1 naming the peer (`HostError::Peer`,
  `host/component.rs:420-428`), as `play --component` does; SIGINT and SIGTERM end it with 130 and
  143. Reconnecting is out of scope.

## Acceptance

- `rally_split_matches_one_process`: a served `run` of rally with `laptop.toml`, and three
  `run --component` processes with `laptop-processes.toml`, are sent the same `OpenMatch` and the
  same N `Tick` commands through the table's ingress; the `MatchState` JSON of both is equal after
  each command.
- `a_second_specification_runs_split`: the `notes` fixture
  (`crates/spindle-control/tests/fixtures/notes`) run as two `run --component` processes, `pad`
  sent one `notes.pad.WriteNote` on its ingress: the telemetry frame the `shelf` process sends
  to `SPINDLE_TELEMETRY` (a collector bound by the test; `SPINDLE_INSTANCE_ID` set too, `crates/spindle-telemetry/src/sender.rs:82-84`) counts `notes.shelf.ShelveNote` 1.
- `run_component_serves_on_the_inherited_listeners`: with listeners bound by the test and handed
  at `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD`, a command sent to the handed ingress before the
  peer links is answered once the peer links, on those sockets.
- `a_missing_peer_is_named`: a component whose events lead to a peer with no
  `SPINDLE_PEER_<COMPONENT>` exits 1 naming the peer and the variable, before anything runs.
- `a_served_flag_with_component_is_refused`: `run --component` with `--port`, with `--state` and
  with `--scenario` each exits 2 naming the conflict.
- `run_component_accepts_the_launcher_environment`: with every variable `deploy` sets for an
  instance (`crates/spindle-cli/src/deploy.rs:56-62`, `crates/spindle-control/src/control.rs:603-604`)
  in its environment, `run --component` is not refused by D3 and links.
- The existing `play --component` cases in `crates/spindle-cli/tests/spindle-cli/processes.rs` pass
  unchanged.
- `task docs-check` passes with `website/docs/reference/cli.md` regenerated.
- Each new case has a bound under 60 s, asserted as `processes.rs:41-59` does.

## Scope

Derived 2026-11-29 by one scoping pass, read at 44615f339 (`unit/w44-listeners`). Every line is
**cited** (read from the story or the tree) or **inferred**.

- `crates/spindle-cli/src/component.rs`: the link set-up and loop (`Playing` `:32`, `play` `:58`,
  `linked` `:115`, `ingress` `:246`, `inherited_listener` `:280`, `serve` `:287`, `refused`
  `:302`, `peer_addresses` `:310`, `print` `:358`) split from the rally-only parts — cited
- `crates/spindle-cli/src/cli.rs`: `Command::Run` `:311-703` gains `component`, `listen`,
  `link_within` with clap conflicts against the served-only flags and `scenario` (`:701`);
  `Command::Play` `:746-779` is the model — cited
- `crates/spindle-cli/src/main.rs`: the `Command::Run` destructure `:243-272` and a dispatch arm
  beside `Command::Play` `:312-330` — cited
- `crates/spindle-host/src/host/component.rs`: `Host::component` `:454`, `peers` `:511`,
  `connect` `:556`, `accept` `:618`: read, not changed — cited
- `crates/spindle-cli/tests/spindle-cli`: the new cases — inferred
- `crates/spindle-control/tests/fixtures/notes`: read as the second specification — inferred
- `website/docs/reference/cli.md`, generated by `task docs-generate` — cited
- `website/docs/concepts/environment-and-admission.md:66`, `website/docs/examples/rally.md:94`,
  `CHANGELOG.md` `### Added` — inferred
- Not touched: `crates/spindle-channel`, `crates/spindle-timer`, `crates/spindle-host/src/host.rs`,
  `crates/spindle-ingress/src/observe/metrics.rs`, `crates/spindle-cli/src/serve.rs` — cited

## Delivered

Wave 45, unit U2, merged into wave/45 at aeab6df53 (unit bc1db1187, adversary merge a5e255928 of f378c3b83, round 2 8d736dde9). The adversary's red cases: a component whose external cause the environment binds to an `[http.<name>]` call exits 1 under `run --component`, which the help did not say; `/__spindle/ready` answered ready while commands were held during linking.

Changed from the plan, during the wave:

- A component with an external cause is refused before it listens, exit 1, naming each cause; the help names the refusal. Answering such causes split is `story:run-component-answers-external-causes` (draft).
- `--link-within` and `SPINDLE_SETTING_LINK_WITHIN` are checked only with `--component` (`cli::Split`).
- While it links, the ingress answers `GET /__spindle/ready` 503 with `"linking": true` (`spindle.observe.Readiness` gains the optional `linking`), and a request still held when the run ends is answered 503.
