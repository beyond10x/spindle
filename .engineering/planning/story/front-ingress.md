---
format: aep.planning-md/3
id: story:front-ingress
kind: story
status: implemented
title: One front ingress serves a split run's whole surface
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
- depends_on: story:http-caller-proves-actor
- depends_on: story:committed-events-survive-restart
- depends_on: story:test-step-headroom
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/front.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/front-split
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/front-split/domains/ledger.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/front-split/domains/visit.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/front-split/environment.toml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/front-split/system.yaml
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w55_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/front.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/run_component.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-ingress/src/answer.rs
- confidence: cited
  path: crates/spindle-ingress/src/console.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-ingress/src/router.rs
- confidence: cited
  path: crates/spindle-ingress/src/surface.rs
- confidence: cited
  path: crates/spindle-target/src/lib.rs
- confidence: cited
  path: crates/spindle-target/src/process.rs
- confidence: cited
  path: docs/design/spindle.md
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs
- confidence: cited
  path: website/docs/examples/rally.md
- confidence: cited
  path: website/docs/reference/cli.md
- confidence: cited
  path: website/docs/status.md
revision: 12
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T10:22:31Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-12-01T10:22:31Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-12-01T12:37:19Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
# One front ingress serves a split run's operations

Accepted by the owner on 2026-11-30 with D2 A: a process in front of the components changes how a
split run is reached, and the front becomes a caller source recorded in
`architecture-decision-record:http-caller-proof`.

## Outcome

`b10x-spindle run <spec> --environment <file> --front` runs no component. It serves every command
and view route of the components reached over the network, and forwards each request to the
process of the component whose surface carries the route.

- Each component's ingress address comes from `SPINDLE_INGRESS_OF_<COMPONENT>`, and the guard
  token from the setting `ingress_token` (`SPINDLE_SETTING_INGRESS_TOKEN`), the same token
  `deploy` gives every instance (D1).
- The front proves the caller with the served run's own sources (`--fixed-actor`,
  `--trusted-caller-header`, `--caller-token`). It refuses an unproven or ungranted request itself
  and forwards nothing. It passes the caller to the component in `Spindle-Caller`, beside the
  secret of `--front-secret <FILE>` in `Spindle-Proxy-Secret`. A component started with
  `run --component --trusted-caller-header Spindle-Caller --trusted-caller-secret <FILE>` trusts
  that header only beside that secret (D2, D3).
- The answer is the component's answer: the same status and the same body bytes. The forwarded
  request carries the method, path, query, `Content-Type` and body, the `Host` and token the
  component's guard checks, and the front's caller headers. No other header of the client's goes
  through.
- A component that cannot be reached answers `503` naming it, `committed: false`. A component that
  took the request and gave no answer answers `502`, `committed: "unknown"` (D5). Every other
  component keeps answering, a slow one included (D6).
- The front answers `GET /api/model` and `GET /api/served` itself. Every other console route
  answers `501` naming the route and the split run (D4).
- A flag that needs a host in this process is refused with `--front` (exit 2, D8).
- `architecture-decision-record:http-caller-proof` records the front as a caller source. The unit
  delivers the section's text as a file named in its report. The coordinator writes it into the
  store at the merge into `wave/55` (D2).

The epic's acceptance line this story closes: "Rally run as three `run --component` processes
behind one `run --front` reaches the same `MatchState` as one `run` process after the same
commands and ticks" (`.engineering/planning/epic/split-run.md:88-89`).

Relations:

- `decomposes epic:split-run`;
- `depends_on story:run-one-component` and `story:http-caller-proves-actor`;
- `depends_on story:committed-events-survive-restart`: it reshaped `RunComponent`, `Linking` and
  the `--component` help this story edits;
- `depends_on story:test-step-headroom`: it moved the waits this story's limits and settle bound
  read.

The coordinator writes the two new edges into the store at approval. Wave 55 forks from `wave/54`
once wave 54 is merged.

Every line reference is read at 27f749ad8 (wave 54 integrated).

## Why

The epic's outcome: "one front ingress serves the whole surface, forwarding each operation to the
process that accepts it" (`.engineering/planning/epic/split-run.md:18-20`). The epic held this
story for the owner's acceptance (`:111-114`), given on 2026-11-30.

What exists now:

- `run --component` (wave 45, `story:run-one-component`) serves a component reached over the
  network at the setting `ingress`, on loopback only. Every request must carry the token in
  `ingress_token` and a `Host` of `127.0.0.1:<port>` (`crates/spindle-cli/src/component.rs:667-714`,
  the `Guard` at `crates/spindle-ingress/src/listener.rs:274-330`).
- The component's surface holds its own routes, no console route and no caller source
  (`Surface::new` at `component.rs:696`). A command that reads its caller answers `501` there.
- A caller is proven only by a served run (`crates/spindle-cli/src/cli.rs:523-603`). Every caller
  flag is refused with `--component` (`cli.rs:1330-1335`), so a split run cannot serve a command
  that reads its caller.
- `deploy` gives one `ingress_token` per deployment to every instance
  (`crates/spindle-control/src/control.rs:31-34`, `:682-683`). The control process holds it too,
  for its view reads (`:517-519`).
- `spindle-cli` already depends on hyper's HTTP/1 client (`crates/spindle-cli/Cargo.toml:26`,
  `src/calls.rs`). `spindle-ingress` builds hyper with the server feature only
  (`crates/spindle-ingress/Cargo.toml:21`).

Revision 4 of this draft held three readings that the tree contradicts:

- `SPINDLE_PEER_<COMPONENT>` is the peer's link address (`crates/spindle-target/src/process.rs:35-37`),
  not its ingress.
- A component process serves no console route, so `/api/events` and `POST /api/reset` have nothing
  to gather from. Rally's paddles and ball have no ingress at all: only the table is
  `reached_by: network` (`examples/rally/ess/components.yaml:18`, `:32`, `:46`). Gathering is not
  in the epic's outcome (D4).
- A forwarder in `crates/spindle-ingress/src/forward.rs` would need hyper's client feature in a
  crate the browser and Node builds compile (D7).

## Decisions

- D1 (default A): where the front finds each component.
  - A (default): one variable per component reached over the network,
    `SPINDLE_INGRESS_OF_<COMPONENT>` (`env_name` of the component,
    `crates/spindle-target/src/process.rs:47-57`). The prefix is a new constant beside
    `ENV_PEER_PREFIX` (`:37`). The token comes from the setting `ingress_token`. A missing or
    malformed variable, or a missing token, exits 1 before listening, naming every such
    component and variable, as `peer_addresses` names peers (`component.rs:746-792`). The
    prefix is not `SPINDLE_INGRESS_`, so that a component named `fd` cannot read
    `SPINDLE_INGRESS_FD` (`process.rs:32`).
  - B: a repeated flag `--route <component>=<address>`. Not taken: the launcher contract passes
    addresses as variables, and `story:deploy-launches-any-model` would have to build a command
    line.
  - C: derive the ingress from `SPINDLE_PEER_<COMPONENT>`. Not possible: that is the link
    address, and a component's ingress is another socket.
- D2 (A, the owner's decision of 2026-11-30): how the proven caller reaches the component.
  - A (decided): the front acts as the trusted proxy of the existing caller-header path.
    - It sends the caller it resolved as `Spindle-Caller: {"actor", "caller"}` (the shape
      `--trusted-caller-header` reads, `cli.rs:540-544`) and the secret read from
      `--front-secret <FILE>` in `Spindle-Proxy-Secret` (`Surface::SECRET_HEADER`,
      `crates/spindle-ingress/src/surface.rs:1422`).
    - `run --component` accepts `--trusted-caller-header`, `--trusted-caller-secret` and
      `--trusted-caller-secret-header`: they leave `RunComponent`'s conflicts (`cli.rs:1332-1334`).
      Its ingress surface is then `Surface::proving_callers` (`surface.rs:1535`) in place of
      `Surface::new` (`component.rs:696`).
    - The component needs no new code in `spindle-ingress`: the guarded listener already checks
      the token first (`listener.rs:1068-1074`), then the secret and the caller header
      (`:1097-1103`, `:1209-1222`).
    - A front with a caller source and without `--front-secret` exits 1. So does
      `--front-secret` without a caller source.
    - Both mismatches fail closed. A proving component behind a front that sends no caller
      answers `403`. A plain component behind a proving front answers a command that reads its
      caller `501`, and the front has already checked the grant (D3).
    - The ADR amendment (the coordinator's decision on ownership). The unit does not write the
      planning store. It delivers the text of a section "Amendment 2026-11-30: the front of a
      split run" as a file in the implementor's scratch, not committed, named in its report.
      - The text says that the front is a caller source: its own caller source proves the
        request, and the component trusts `Spindle-Caller` only beside the `--front-secret`
        secret. It names the owner's acceptance of 2026-11-30.
      - It leaves the ADR's Decision (`architecture-decision-record/http-caller-proof.md:34-38`),
        "B and C stay possible later as other sources of the same caller", as written.
      - At the merge of the unit into `wave/55`, the coordinator writes it with
        `aep plan artifact body architecture-decision-record:http-caller-proof --section
        "Amendment 2026-11-30: the front of a split run" --from <file>`.
      - The coordinator also adds the edge `decides: story:front-ingress` with
        `aep plan artifact relate`, beside the ADR's `decides: story:http-caller-proves-actor`
        (`:6-7`). Then it runs the guard: `aep plan artifact show` and
        `aep plan artifact validate`.
  - Not taken by the owner:
    - B: forward the client's proof unchanged; every component runs the front's caller source.
      Each component would fetch the key set itself, and each would trust the outside proxy's
      secret.
    - C: the `ingress_token` is the secret, with no new flag. The control process holds that token
      (`control.rs:517-519`) and could then assert any caller.
- D3 (default A): who refuses an unproven or ungranted request.
  - A (default): the front, before it forwards, with the same check a served run makes
    (`answered_as`, `crates/spindle-ingress/src/answer.rs:339`, exposed through a new `Exchange`
    method). The component checks again. Nothing reaches a component for a request the front
    refuses.
  - B: forward everything and let the component decide. Not taken: under a D2 mismatch, a plain
    component would run a command the caller's grant does not name.
- D4 (default A): the console routes at the front.
  - A (default): `GET /api/model` (`console::model`, `crates/spindle-ingress/src/console.rs:105`)
    and `GET /api/served` (`console::served`, `:545`) are answered by the front. `GET /api/events`,
    `GET /api/history`, `POST /api/reset`, the dead-letter routes and the clock routes answer `501`
    `{"refused": "<route> is not served by the front of a split run", "committed": false}`, and
    nothing is forwarded. `--console off`, and the default off loopback, turn them all to `404`, as
    on a served run (`cli.rs:494-504`).
  - B: gather. `/api/events` would merge every component's events, and `POST /api/reset` would
    reset each one. Not taken here: component processes serve no console route, a merged cursor
    across processes has no order to keep, and a component without network reach has no ingress
    to ask. This would be a story of its own after `story:component-process-observe`.
  - C: no console route at the front (`404`). Not taken: a console reading `/api/model` and
    `/api/served` works against the front at no cost.
- D5 (default A): what a failed forward answers.
  - A (default): no connection is made: `503`, `{"refused": "<component> did not answer at
    <address>: <error>", "committed": false}`. The request was written and the connection broke,
    or the answer was not HTTP: `502`, `committed: "unknown"`, since the command may have run
    (`Answer::unknown`, `answer.rs:110`).
    - No answer within the front's request time gets the listener's own `504`
      (`listener.rs:1365`, `handed`), and the late answer is dropped.
    - The front's request time is `--request-timeout`, 30 s by default (`Limits::request_time`).
      That is above a component's settle bound, 10 s by default (the setting `settle_within`,
      `component.rs:634-658`).
  - B: `503` for every failure. Not taken: `committed: false` invites a resend of a command that
    may have run.
- D6 (default A): forwards at once.
  - A (default): each exchange the listener hands over is forwarded on a thread of its own. The
    listener's connection cap bounds them (`--max-connections`, `Limits::connections`,
    `surface.rs:1205`). A component holding a call for up to 30 s holds no other component's
    requests.
  - B: one forward at a time on the front's thread. Not taken: one slow component stalls them
    all.
- D7 (default A): where the forwarder lives.
  - A (default): `crates/spindle-cli/src/front.rs`, on the hyper client `spindle-cli` already
    has. No new crate, and `spindle-ingress` keeps a server-only hyper.
  - B: `crates/spindle-ingress/src/forward.rs`. Not taken: it adds hyper's `client` feature to a
    crate that `spindle-wasm`, `spindle-embed` and `spindle-node` compile.
- D8 (default A): the flags beside `--front`.
  - A (default): `--front` lives in `RunComponent` (`cli.rs:1306-1362`), boxed as `--component`
    is. It conflicts in clap (exit 2) with `--component`, `--state`, `--scenario`, `--stdin`,
    `--seed`, `--decisions`, `--answer-default`, `--clock`, `--mint-seed`, `--drop-retries`,
    `--http`, `--observe`, `--observe-requests` and `--observe-series`. The conflict with
    `--state` sits on `--front` itself, since `--component` no longer carries one (Scope,
    "Changed under this story in wave 54").
    - It keeps the listening flags (`--port`, `--address`, the TLS flags, `--console`, `--drain`,
      `--max-connections`, `--max-head-bytes`, `--request-timeout`, `--log-format`) and the
      caller sources, with the served run's checks: one caller source, and off loopback a proxy
      secret or a token over TLS (`crates/spindle-cli/src/main.rs:869-986`).
    - Its `Limits` are built as the served run's are (`main.rs:388-393`), `body_read` left at
      `Limits::DEFAULT` (`surface.rs:1227`, `:1239`), which no flag sets.
    - `--http` is refused because a component serves ESS's derived routes only (`--http`
      conflicts with `--component`, `cli.rs:1324`).
    - The front's surface is built with the constructors that reach each component's own store
      (`Surface::new`, `fixing_callers`, `proving_callers`, `verifying_tokens`), not
      `Surface::reaching` (`crates/spindle-cli/src/serve.rs:453`). Its `501` routes are therefore
      those of the components.
  - B: accept `--http` and map a binding's routes onto the derived routes. Not taken: not in the
    epic's outcome.

## Acceptance

The new cases are in `crates/spindle-cli/tests/spindle-cli/front.rs` unless named otherwise.
Every listener binds on loopback. A stub component is a listener the case binds that records the
request and answers what the case gives it, as `http_cause.rs:68-98` does. The caller cases use
the new fixture `crates/spindle-cli/tests/fixtures/front-split`, two components reached over the
network:

- `desk`: `porch.visit` as in `trusted-caller`, whose `RecordVisit` reads `{caller: person_id}`
  and whose `VisitLog` only `Auditor` may read;
- `ledger`: a command that reads no caller.

Each case's planned time is in brackets. It is read against what the same kind of case takes on
CI today: `run_component::rally_split_matches_one_process` 0.43 s,
`run_component::a_second_specification_runs_split` 1.03 s, a `caller_token` case 0.01-0.04 s.

- `the_front_reaches_the_accepting_component` (D1) [about 0.6 s]: the epic's case. A served `run`
  of rally on `laptop.toml`, and three `run --component` processes on `laptop-processes.toml`
  behind `run --front`, are sent the same `OpenMatch` and N `Tick` commands, the split run through
  the front. Each status is equal, and the `MatchState` JSON is equal after each command, as
  `run_component.rs:412` compares it at the table's ingress.
- `the_front_relays_the_component_answer_byte_for_byte` [about 0.05 s]: a stub answers `201` with
  the body `{ "outcome" :"x",  "published":[] }` (spacing kept). The front answers `201` with that
  body, byte for byte, as `application/json`.
- `the_front_forwards_no_client_header` [about 0.05 s]: the client sends `Authorization: Bearer
  other`, `Spindle-Caller`, `Spindle-Proxy-Secret` and `X-Client`. The stub receives the method,
  path, query, `Content-Type` and body sent, `Host: 127.0.0.1:<port>` and
  `Authorization: Bearer <ingress_token>`, and none of the client's four headers.
- `an_unreachable_component_answers_503` (D5) [about 0.05 s]: `SPINDLE_INGRESS_OF_LEDGER` names an
  address nothing listens on. A request routed to `ledger` answers `503` naming `ledger` and that
  address, with `committed: false`.
- `an_answer_cut_off_after_the_request_answers_502_unknown` (D5) [about 0.05 s]: the stub reads
  the whole request and closes without answering. The front answers `502` naming the component,
  with `"committed": "unknown"`.
- `other_components_keep_answering` (D6) [about 0.05 s]: with `ledger`'s address dead, a request
  routed to `desk`'s stub is answered as before.
- `a_slow_component_holds_no_other` (D6) [about 0.1 s]: `ledger`'s stub takes a request and holds
  its answer until the case releases it, a channel the case owns, with no timer. While `ledger`'s
  request is held, the case sends a request routed to `desk`'s stub and reads `desk`'s answer.
  Only then does it release `ledger`'s stub, and `ledger`'s answer then arrives. Before the
  change, with one forward at a time, `desk`'s answer cannot arrive while `ledger` is held. The
  case's read of it then ends at the `START_WITHIN` bound and fails.
- `the_front_forwards_the_proven_caller` (D2) [about 0.5 s]: `front-split` as two
  `run --component` processes, each with `--trusted-caller-header Spindle-Caller
  --trusted-caller-secret <f2>`, behind `run --front --trusted-caller-header X-Caller
  --trusted-caller-secret <f1> --front-secret <f2>`. A `RecordVisit` sent to the front with the
  proof of `Member` and person P commits. `VisitLog`, read through the front as `Auditor`, lists
  one row whose `person_id` is P.
- `the_front_sends_the_fixed_caller` (D2) [about 0.05 s]: `run --front --fixed-actor
  porch.visit.Member --fixed-caller '{"person_id": P}' --front-secret <f2>` before a stub. The stub
  receives `Spindle-Caller` `{"actor": "porch.visit.Member", "caller": {"person_id": P}}` once,
  and `Spindle-Proxy-Secret` with the secret of `<f2>`.
- `an_unproven_request_is_refused_at_the_front` (D3) [about 0.05 s]: with the front proving
  callers, a request without the proof answers `403` `{"refused": "not granted", "actor": null}`,
  and the stub receives no connection.
- `an_ungranted_caller_is_refused_at_the_front` (D3) [about 0.05 s]: `RecordVisit` sent with the
  proof of `Auditor` answers `403` naming `porch.visit.Auditor`, and the stub receives no
  connection.
- `a_component_refuses_a_caller_sent_around_the_front` (D2) [about 0.5 s]: sent straight to
  `desk`'s process with the ingress token, a `RecordVisit` carrying `Spindle-Caller` and no
  `Spindle-Proxy-Secret` answers `403` `{"refused": "not granted", "actor": null}`. So does one
  with a wrong secret. The same request without the ingress token answers `401`. `VisitLog`, read
  through the front as `Auditor`, lists no row.
- `a_missing_component_address_is_named` (D1) [about 0.03 s]: `run --front` on `front-split` with
  only `SPINDLE_INGRESS_OF_DESK` set exits 1 before its listening line. The message names `ledger`
  and `SPINDLE_INGRESS_OF_LEDGER`.
- `a_front_without_the_ingress_token_is_named` (D1) [about 0.03 s]: with both addresses and no
  `SPINDLE_SETTING_INGRESS_TOKEN`, the front exits 1 before listening, naming that variable.
- `a_caller_source_without_the_front_secret_exits_1` (D2) [about 0.05 s]: `--front` with
  `--trusted-caller-header` and its secret, and no `--front-secret`, exits 1 naming
  `--front-secret`. `--front-secret` with no caller source exits 1 naming it too.
- `a_host_flag_with_front_is_refused` (D8) [about 0.2 s, 14 short runs]: each flag of D8 A's
  conflict list, given with `--front`, exits 2, and its error line names the flag and `--front`.
  A case does not pass on clap's exit 2 for an unknown flag: each reads its error line.
- `the_front_answers_the_model_and_served_routes` (D4) [about 0.15 s]: `GET /api/model` at the
  front equals what a served `run` of `front-split` answers. `GET /api/served` has one row per
  command and view of `desk` and `ledger`. The values below are those `console::served`
  (`crates/spindle-ingress/src/console.rs:545-570`) writes: `served` is
  `route.unserved().is_none()`, and `reason` is the `Unserved` text, written only where the route
  is not served.
  - Front with no caller source: the `RecordVisit` row has `"served": false` and `"reason": "this
    ingress does not serve the caller attributes it reads (`person_id`), which no HTTP caller
    proves here"`. That text joins `Unserved::Ingress`'s display
    (`crates/spindle-ingress/src/surface.rs:392-399`) and the route's refusal (`:2332-2340`), as
    `caller.rs:26-27` pins it for a served run. The `VisitLog` row has `"served": true` and no
    `reason`: a read-granted view without a caller is refused per request, not marked unserved
    (`surface.rs:2152`).
  - Front with `--trusted-caller-header X-Caller --trusted-caller-secret <f1> --front-secret <f2>`,
    the request carrying `Spindle-Proxy-Secret: <f1>`, as a proving run's console requires:
    the `RecordVisit` row and the `VisitLog` row each have `"served": true` and no `reason`.
- `other_console_routes_answer_501_at_the_front` (D4) [about 0.05 s]: `GET /api/events`,
  `GET /api/history`, `POST /api/reset`, `GET /api/dead-letters`, `POST /api/dead-letters/replay`,
  `GET /api/clock` and `POST /api/clock` each answer `501` naming the route. No stub receives a
  connection.
- `run_component::a_served_flag_with_component_is_refused` changes [unchanged, 0.14 s on CI]:
  `REFUSED_WITH_COMPONENT` (`crates/spindle-cli/tests/spindle-cli/run_component.rs:1019-1053`)
  drops `["--trusted-caller-header", "X-Caller"]` and `["--trusted-caller-secret", "secret"]`
  (`:1036-1037`), going from 26 entries to 24. Every remaining flag is still refused (`:1100`).
- Deliverable, the ADR amendment (D2): the unit's report names a file in the implementor's
  scratch, not committed. It holds the section text of D2 for "Amendment 2026-11-30: the front of
  a split run". The unit writes nothing to `.engineering/planning/`, and `git diff --stat` against
  the unit's base lists no file there.
- Guard, at the merge into `wave/55` and run by the coordinator after the two `aep` writes of D2:
  `aep plan artifact show architecture-decision-record:http-caller-proof` prints the amendment
  section and the edge `decides: story:front-ingress`, and `aep plan artifact validate` passes.
- Unchanged and passing: the rest of `run_component.rs`, `processes.rs`, `trusted_caller.rs`,
  `adversary_trusted_caller.rs`, `caller_token.rs`, `split_causes.rs` and `split_restart.rs`.
- `task docs-check` passes with `website/docs/reference/cli.md` regenerated. `cargo clippy
  --workspace --all-targets -- -D warnings` passes.
- Budget: every wait in a new case is bounded (`START_WITHIN`, 30 s, `run_component.rs:30`), and
  each case ends within 60 s. No case makes a request off loopback or a model call.
  - The 18 new cases plan about 2.7 s of test time in all, and none is over 5 s.
  - The workspace step runs 47.8 s locally after wave 54. On CI the step tracks the summed test
    time at a ratio of about 0.13 (`story:kpi-sampled-band-holds-runner-spread`, Why § 1), so it
    moves by under 1 s, well inside 120 s.
  - The report names each new case's time, and any over 5 s by name.

## Scope

Every line reference is read at 27f749ad8. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong).

- **Primary surface:** a new `crates/spindle-cli/src/front.rs` (D7): the address and token
  set-up, the forward over hyper's client, and the loop over `Listener::next`. Inferred.
- **Files:** `crates/spindle-cli/src/cli.rs`. Cited.
  - The `run` help: one sentence at the end of the `--component` paragraph (`:341-394`) on the
    trusted-caller flags, and a `--front` paragraph after it.
  - `--address` (`:478-491`) names `--front` beside the served run.
  - `RunComponent` (`:1306-1362`): the `front` flag and its conflicts. Three conflicts leave
    `component` (`:1332-1334`). Its doc (`:1310-1314`) names the trusted-caller flags as taken.
- **Files:** `crates/spindle-cli/src/main.rs`. Cited.
  - The dispatch of a served `run` (`:326-397`) passes `front`.
  - `Execute` (`:788-838`) gains it.
  - In `execute` (`:840`), the front branches off after admission and `networked`
    (`:988-1006`), before the state, egress and answering set-up. The caller-source and
    off-loopback checks before it (`:869-986`) run unchanged.
  - The `run --component` arm (`:278-309`) passes the trusted-caller flags.
  - `mod front;` goes in the module list (`:3-23`).
- **Files:** `crates/spindle-cli/src/component.rs`: `Linking` (`:34-48`) carries the caller
  header and secret beside `state` and `settle_within`; `ingress` (`:667-714`) builds
  `Surface::proving_callers` at `:696` when they are given. Cited.
- **Files:** `crates/spindle-cli/src/serve.rs`: `proxy_secret` (`:181`) and `callers` (`:234`) are
  reused for the front's secret and fixed callers. `networked` (`:31-43`) gives the components the
  front routes. The surface construction (`:453-506`) is the model for the front's, without
  `reaching`. Cited; changed only where the front shares a function, which is inferred.
- **Files:** `crates/spindle-ingress/src/listener.rs`: `Exchange` (`:60-185`) gains read access to
  the request's path (`Pending::path`, `crates/spindle-ingress/src/router.rs:256`). It also gains
  the caller check of `answered_as` (`answer.rs:339`) and a reply from a `Response`
  (`router.rs:43-71`) whose body is kept as given. Inferred.
- **Files:** `crates/spindle-target/src/process.rs`: `ENV_INGRESS_OF_PREFIX` beside
  `ENV_PEER_PREFIX` (`:37`). Cited.
- **Tests:** `crates/spindle-cli/tests/spindle-cli/front.rs` (new) and its `mod front;` line in
  `crates/spindle-cli/tests/spindle-cli/main.rs`. Inferred. `run_component.rs:1019-1053`. Cited.
- **Fixture:** `crates/spindle-cli/tests/fixtures/front-split/` (new: `system.yaml`, two domains)
  and an environment beside it with `channel = ["tcp"]` and `ingress.network` bound to
  `http-loopback`. Inferred.
- **Planning store, written by the coordinator and not by the unit:** cited.
  - `.engineering/planning/architecture-decision-record/http-caller-proof.md`
    (`architecture-decision-record:http-caller-proof`): the amendment section and the
    `decides: story:front-ingress` edge (D2), written with `aep plan artifact body --section` and
    `aep plan artifact relate` at the merge of the unit into `wave/55`, from the text file the
    unit's report names. The guard runs then.
  - This story's two new edges, `depends_on story:committed-events-survive-restart` and
    `depends_on story:test-step-headroom`, are written at approval.
  - The unit's diff holds no file under `.engineering/planning/`.
- **Documents:**
  - `docs/design/spindle.md` § 11: a new row after the caller-token row (`:435`), with the front,
    D2 and D4. Inferred.
  - `AGENTS.md`: the rows `crates/spindle-cli/` (`:40`, `--front`, `src/front.rs`),
    `crates/spindle-ingress/` (`:38`, the new `Exchange` methods) and `crates/spindle-target/`
    (`:28`, the new prefix). Cited.
  - `website/docs/examples/rally.md`: one paragraph after the `run --component` paragraph
    (`:124-138`) on the front. Cited.
  - `website/docs/reference/cli.md`, generated by `task docs-generate`. Cited.
  - `crates/spindle-docs/src/status.rs`: a shipped row beside the "Three processes" row
    (`:397-403`), and its generated `website/data/status.json` and `website/docs/status.md`.
    Inferred.
  - `CHANGELOG.md`: one entry under `## [Unreleased]`, `### Added` (`:7-9`), after wave 54's
    entries. Inferred.
- **Not touched:** `crates/spindle-host`, `crates/spindle-channel`, `crates/spindle-control`
  (`deploy` launches no front and passes no trusted-caller flag: that is
  `story:deploy-launches-any-model`'s), `crates/spindle-ingress/Cargo.toml`, `Cargo.lock`. Cited.
- **Confidence:** high for the component side of D2, which reuses the served run's path line for
  line. Medium for the `Exchange` additions and where the front's loop shares code with
  `serve.rs`.
- **Changed under this story in wave 54:** cited.
  - `REFUSED_WITH_COMPONENT` lost `--state` (`story:committed-events-survive-restart`). It is now
    a slice of 26 entries (`run_component.rs:1019-1053`, its doc at `:1013-1018`), and this story
    drops two to 24.
  - `RunComponent`'s conflicts no longer hold `state` (`cli.rs:1318-1345`); `--state` keeps a
    component's state across runs (`cli.rs:1310-1314`). This story takes the three
    trusted-caller entries out of that list, and `--front` carries its own `--state` conflict.
  - The `--component` help paragraph grew with the restart, `--state` and PostgreSQL text
    (`cli.rs:373-390`). This story's sentence goes after that text, and the `--front` paragraph
    after `:394`.
  - `Linking` gained `state` and `settle_within` (`component.rs:41-45`), read in the
    `run --component` arm (`main.rs:287`, `:296-297`). The caller fields go beside them.
  - `Limits` gained `body_read` (`surface.rs:1224-1227`, default `:1239`), set by no flag. The
    front's `Limits` keep it at `..Limits::DEFAULT`, as `main.rs:388-393` does.
  - A component's settle bound is the setting `settle_within` (`component.rs:634-658`), 10 s by
    default. The front's request time, 30 s by default, stays above it (D5).
- **Would collide with:** any unit that edits `RunComponent`, the `run` help's `--component`
  paragraph, `component.rs`'s `ingress` or `Linking`, `Exchange`, the `spindle-cli` row of
  `AGENTS.md`, or `architecture-decision-record:http-caller-proof`. Wave 55 holds this story
  alone.
- **Not in this story:** gathering `/api/events` and resetting through the front (D4 B), `--http`
  at the front (D8 B), `deploy` launching a front, readiness at the front that reads the
  components', and several instances of one component behind the front (the epic excludes them,
  `epic/split-run.md:108-109`).

## Delivered

Wave 55, unit U1, merged into wave/55 at 41da0dbb3 (unit 5c46b5705, adversary cases 1df107e60 merged at f5eed9a80, round 2 5bf5d14f8). `run --front` runs no component: it serves every command and view route of the components reached over the network and the console routes, proves the caller with its own caller source, checks the grant, and forwards each request to the component's ingress at `SPINDLE_INGRESS_OF_<COMPONENT>` with the token of the setting `ingress_token`; a missing address or token exits 1 naming each. It passes the proven caller in `Spindle-Caller` beside the secret of `--front-secret <FILE>` in `Spindle-Proxy-Secret`. A component started with `--trusted-caller-header Spindle-Caller --trusted-caller-secret <FILE>` trusts that header only beside that secret; both mismatches fail closed. A flag that needs a host in the front process is refused with `--front` (exit 2). The amendment "the front of a split run" of `architecture-decision-record:http-caller-proof` was written at the merge (b061f7541).

The adversary found two red cases: a component given `--trusted-caller-secret-header` refused every caller the front proved, though the help listed the flag as one that trusts a front; and an answer over 16 MiB came back `502` claiming `committed: "unknown"` for a view read, with no document naming the limit. Round 2 refuses `--trusted-caller-secret-header` with `--component` (exit 2, naming the flag), names the 16 MiB limit in the `502` body, the `--front` help and the docs, and answers `committed: false` for a view. Three green adversary cases hold the `504` past `--request-timeout`, the exit-1 refusals of a lone trusted-caller flag, and a SIGTERM that waits for the forward under way (it fails against a mutant that stops at once).

Changed from the plan, during the wave:

- `--trusted-caller-secret-header` does not leave `RunComponent`'s conflicts: the front sends its secret in `Spindle-Proxy-Secret` only.
- The fixture gives `desk` an open view, `porch.visit.Visits`, so it can be read without a caller source; `ledger`'s `MakeEntry` has no grant.
- `crates/spindle-target/src/lib.rs` re-exports `ENV_INGRESS_OF_PREFIX`; the plan did not cite it.
- The `--front` help says "the request time" instead of naming `--request-timeout`, as `listener_limits::run_flags_bound_the_listener` reads the first mention of that flag in the help.
- The workspace test count rose from 2807 to 2831 (19 cases of the unit, 5 of the adversary), taken into `kpi/baseline/test.json`.
