---
format: aep.planning-md/3
id: story:run-component-answers-external-causes
kind: story
status: implemented
title: run --component answers the external causes its environment binds
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
scope:
- confidence: inferred
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/calls.rs
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/adversary-w48-u1-relay/domains/approval.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/adversary-w48-u1-relay/domains/front.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/adversary-w48-u1-relay/system.yaml
- confidence: inferred
  path: crates/spindle-cli/tests/fixtures/split-http-cause
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w45_u2.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w48_u1.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/http_cause.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/run_component.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/split_causes.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 15
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T19:52:03Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T19:52:03Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-30T01:33:22Z", actor: "human:operator", revision: 15, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# run --component answers the external causes its environment binds

## Outcome

`b10x-spindle run --component` answers a component's external causes as a served `run` answers
them: a cause the environment binds to an `[http.<name>]` call is asked of that call, and
`--decisions`, `--answer-default` and the environment's `[decisions]` table answer the others. A
cause no source answers stops the process with exit 1 before it listens, with the host's message.
`play --component` keeps refusing every external cause. The `run` help adds one sentence: a call
blocks its component for up to its `timeout_ms` (at most 30 s), while a peer waits at most 10 s for
what its command led to here (D5).

Today `admit` refuses such a component before its host opens (`refuse_external_causes`,
`crates/spindle-cli/src/component.rs:72-91`, called at `:115`), `Host::component` opens with no
decider (`crates/spindle-host/src/host/component.rs:482`), and clap refuses `--decisions` and
`--answer-default` beside `--component` (`crates/spindle-cli/src/cli.rs:1210-1211`).

Lines are read at a6657c3fa (`wave/48`).

## Why

The epic's outcome: "`b10x-spindle run --component <name>` runs one component of any
specification in its own process" (`.engineering/planning/epic/split-run.md:17-18`). Found by
wave 45's adversary on `story:run-one-component` (case
`adversary_w45_u2::a_cause_bound_to_an_http_call_runs_split`): a specification the served `run`
serves is refused by `run --component`, so "any specification" holds only for specifications
without a bound external cause. The fix needs `spindle-host`, which `story:run-one-component` D2
left unchanged; wave 45 named the refusal in the help instead. `story:deploy-launches-any-model`
launches every instance with `run --component` and would carry the refusal into every deployment.
Filed by the coordinator on 2026-11-29. The epic's story table
(`epic/split-run.md:61-73`) lists neither this story nor its `depends_on` edge from
`story:deploy-launches-any-model`; it is not updated in wave 48.

## Decisions

- D1 (A): a constructor `Host::component_deciding(ir, environment, clock, state, component,
  decider)` beside `Host::component` (`host/component.rs:454`), as `Host::deciding`
  (`crates/spindle-host/src/host.rs:1062`) sits beside `Host::new` (`:1032`). Both open through one
  private function; `Host::component` passes no decider, so its 12 other callers (spindle-host
  tests, `spindle-control-fixture`, `crates/spindle-ingress/src/observe/metrics.rs`) do not change.
  `run --component` builds its decider as the served run builds it (`serve.rs:521-525`):
  `decisions::deciding(&run, None, None)` (`crates/spindle-cli/src/decisions.rs:138`) over
  `decisions::load` (`:93`), `Run::answering_only` (`:46`) and `Run::calling` (`:55`) with
  `Calls::bind` (`crates/spindle-cli/src/calls.rs:104`). No recorder: `--observe` conflicts with
  `--component` (`cli.rs:1226`). The served run's set-up in `execute` (`decisions_file`
  `crates/spindle-cli/src/main.rs:615`, `:864-873`, and `decides` `:914`) moves into one function
  both forms call. Call code stays out of spindle-host (`AGENTS.md:40`: calls are "never in
  `spindle-host` or `spindle-capability`, which the browser worker compiles").
  - The component's bindings (left open by scoping) are derived in the CLI with the two calls
    `Host::component` makes, `spindle_capability::derive(&ir, Some(component))` and
    `spindle_capability::admit` (`host/component.rs:461-475`), so they are the bindings the host
    admits. An accessor does not fit: `Host::placements` (`host.rs:2152`) answers only once the
    host is open, and the decider is handed over when it opens (`Opening.decider`, `host.rs:516`).
    A component admission refuses goes on to `Host::component`, which prints the refusal and exits
    3 as today (`component.rs:117-122`).
  - `Calls::bind` and the check of `decisions_file` see only these bindings: a call that another
    component's cause is bound to is not resolved in this process, so its URL is not checked and
    its `secret_env` not read here.
- D2 (A): `"decisions"` and `"answer_default"` leave the conflicts of `RunComponent`
  (`cli.rs:1210-1211`) and its doc (`:1199-1202`); the `run --component` dispatch
  (`main.rs:228-250`) passes both instead of dropping them with `..` (`:235`). `run --component`
  stops refusing a `[decisions]` table (`component.rs:114`); `play` and `play --component` keep that
  refusal. A `[seed]` table stays refused by both (`component.rs:113`).
- D3: `play --component` keeps refusing external causes: `refuse_external_causes`
  (`component.rs:72`) is called for `play` only, and the `play` help (`cli.rs:794-797`) does not
  change.
- D4: a cause no source answers (`decides` false, `main.rs:914`) opens the host with no decider,
  which refuses it with its own message, "this host answers no external cause" (`host.rs:1255`):
  exit 1 from `admit` (`component.rs:98`), before `link` (`:284`) opens a socket, as the served run
  exits before listening (`serve.rs:566`, `:585`). The text stays:
  `crates/spindle-node/tests/node/refusals.test.mjs:97` and
  `crates/spindle-cli/tests/spindle-cli/served_decisions.rs:367` match it.
- D5 (B, decided by the coordinator after plan critics round 1; the second point scoping left
  open): a call that blocks breaks no link by itself, but it can fail a peer that waits on it. Links have no
  keepalive and no read timeout: each end reads without blocking (`host/component.rs:102`,
  `poll` `:156`), and only a write that blocks is bounded, `WRITE_WITHIN` 5 s (`:58`, `:142`). A
  call that runs a command waits for what it led to on every other process for at most
  `SETTLE_WITHIN`, 10 s (`:62`), then fails `HostError::Peer` "settled nothing it owes within 10s"
  (`:878-892`). A component blocked in an HTTP call (`timeout_ms` up to 30000, `cli.rs:248`)
  settles nothing meanwhile: a peer's request whose events lead to it is answered `501`
  (`crates/spindle-ingress/src/answer.rs:625`), and a peer's tick whose events lead to it ends
  that peer's `run --component` with exit 1 (`ticks::due`, `component.rs:238`), which closes its
  links and so ends this process too.
  - Decided, B: no refusal and no new bound. The `run` help on `--component` (`cli.rs:312-343`)
    gains one sentence, worded: "A call blocks the component for up to its `timeout_ms`, at most
    30 s, while a peer waits at most 10 s for what its command led to here: a peer that waits
    longer fails its request, or on a tick exits 1." `run --component` accepts `timeout_ms` 1 to
    30000, as the served run does; `SETTLE_WITHIN` stays private.
  - Not taken: A, refuse a bound call whose `timeout_ms` is over 5000 (a refusal the epic did not
    ask for, narrowing what the served run accepts); C, raise `SETTLE_WITHIN`, which changes the
    link contract of every split run.

## Acceptance

New cases in a new module `crates/spindle-cli/tests/spindle-cli/split_causes.rs` unless named
otherwise; each runs `probe` of `crates/spindle-cli/tests/fixtures/served-http-cause` with
`channel = tcp`, as `adversary_w45_u2.rs:345-421` does.

- `adversary_w45_u2::a_cause_bound_to_an_http_call_runs_split` (D1), turned around: the dead desk
  at `127.0.0.1:9` (`adversary_w45_u2.rs:348`) becomes a stub desk on `127.0.0.1:0`, started as
  `http_cause.rs:73-88` starts one, replying `{"holds": true}`. One `probe.approval.Ask` sent to the
  split `probe`'s ingress is answered with the status and the outcome `approved` the served run
  answers to the same request, and the desk received exactly one `spindle-external/1` request, its
  `capability` `external.probe.approval.Ask.approved`. Its doc comment (`:336-343`) says so.
- `a_split_call_that_fails_is_answered_as_served` (D1): with the desk replying `503`, the split
  `probe` answers `501`, as a served run answers a failed call (`cli.rs:242-244`).
- `run_component_answers_by_default` (D2): the cause bound to `operator-prompt`,
  `run --component probe --answer-default` listens (no exit 2) and answers a `probe.approval.Ask`
  `not-approved`.
- `run_component_answers_from_a_decisions_flag` (D2): the cause bound to `operator-prompt`,
  `run --component probe --decisions <file>` with `approved = true` listens (no exit 2) and answers
  `approved`.
- `run_component_answers_from_the_decisions_table` (D2): the cause bound to `decisions-file` and
  the file named by the environment's `[decisions]` table with `approved = true`:
  `run --component probe` listens, stderr does not name the `[decisions]` table, and the request
  is answered `approved`.
- `an_unanswered_cause_exits_before_listening` (D4): the cause bound to `operator-prompt`, no flag:
  exit 1, stderr contains "this host answers no external cause", stdout prints no `listening`.
- `play_component_still_refuses_external_causes` (D3, a guard: it passes before the change too,
  since `play --component` refuses external causes today): `play --component probe` on the document of
  the first case exits 1 naming `external.probe.approval.Ask.approved` and
  "play --component answers no external cause"; with a `[decisions]` table it exits 1 naming the
  table.
- `another_components_call_is_not_bound_here` (D1, a guard: it passes before the change too,
  since a component without a cause binds no call today): a new two-component fixture, `probe`
  as in `served-http-cause` and a second component `clerk` without an external cause, on one
  environment with `channel = tcp` that binds `probe`'s cause to `[http.approval-desk]` whose
  `secret_env` names a variable left unset. `run --component clerk` prints `listening` within
  `START_WITHIN`; a served `run` of the same document exits 1 naming the unset variable. It holds
  `Calls::bind` to the component's own bindings once the answering set-up is shared.
- `run_component::a_served_flag_with_component_is_refused` (`run_component.rs:1061`) is changed:
  `REFUSED_WITH_COMPONENT` (`:1017`) drops `["--decisions", "decisions.toml"]` and
  `["--answer-default"]` (`:1048-1049`), 29 entries to 27, and every remaining flag is still
  refused as a conflict with `--component` (`:1100-1115`).
- Unchanged and passing: `http_cause.rs`, `served_decisions.rs`, the rest of `run_component.rs`,
  `processes.rs`, and `crates/spindle-node/tests/node/refusals.test.mjs`.
- `run_help_names_the_call_wait` (D5): the output of `b10x-spindle run --help`, every run of
  whitespace collapsed to one space before matching, contains "A call blocks the component for up
  to its `timeout_ms`, at most 30 s" and "a peer waits at most 10 s for what its command led to
  here", and does not contain "`run --component` answers no external cause".
- `task docs-check` passes with `website/docs/reference/cli.md` regenerated; `cargo clippy
  --workspace --all-targets -- -D warnings` passes.
- Budget: every wait in a new case is bounded (`START_WITHIN` 10 s, `adversary_w45_u2.rs:25`)
  and each case ends within 60 s; every desk listens on loopback, and no case makes a network
  request off loopback or a model call. The test step of `task check` stays within 120 s; the
  report names the time of each new case.

## Scope

Lines read at a6657c3fa (`wave/48`). Every line is **cited** (read from the story or the tree) or
**inferred** (a reading that could be wrong).

- `crates/spindle-host/src/host/component.rs`: `Host::component` `:454-507` gains
  `Host::component_deciding`; `SETTLE_WITHIN` `:62` stays private (D5) — cited
- `crates/spindle-cli/src/component.rs`: `Linking` `:34` carries the answer flags; `admit` `:98`
  (`refuse_decisions` `:114` and `refuse_external_causes` `:115` for `play` only, the host opened
  at `:117`); its doc `:93-97` and `refuse_external_causes`' doc `:70-71` — cited
- `crates/spindle-cli/src/main.rs`: the dispatch `:228-250`; the answering set-up of `execute`
  `:864-873`, `:914` moved into one function; `decisions_file` `:615` and `refuse_decisions` `:553`
  read — cited
- `crates/spindle-cli/src/cli.rs`: the `run` help on `--component` `:326-330` (the refusal
  sentence, replaced by the D5 sentence) and `:339-340` (`[decisions]` no longer refused);
  `RunComponent` doc `:1199-1202` and conflicts `:1210-1211` — cited
- `crates/spindle-cli/src/decisions.rs`, `crates/spindle-cli/src/calls.rs`, `serve.rs`: read and
  reused, not changed — cited
- `crates/spindle-cli/tests/spindle-cli/adversary_w45_u2.rs` `:336-421` — cited
- `crates/spindle-cli/tests/spindle-cli/run_component.rs`: `REFUSED_WITH_COMPONENT` `:1017`,
  entries `:1048-1049` — cited
- `crates/spindle-cli/tests/fixtures/split-http-cause` (new): `probe` and `clerk` — inferred
- `crates/spindle-cli/tests/spindle-cli/split_causes.rs` (new) and its `mod` line in
  `crates/spindle-cli/tests/spindle-cli/main.rs` — inferred
- `crates/spindle-cli/tests/spindle-cli/http_cause.rs`: the stub desk (`Desk` `:68-98`) made
  reachable from the other modules, or copied — inferred
- `website/docs/concepts/environment-and-admission.md`: `:153-155` (a component run on its own
  answers no external cause) and `:436-438` (`run --component` leaves the list that refuses a
  `[decisions]` table) — cited
- `website/docs/reference/cli.md`, generated by `task docs-generate` (`run` `:126`, the
  `--component` row `:167`) — cited
- `AGENTS.md:40`: the `spindle-cli` row says `--component` answers external causes as a served run
  — inferred
- `CHANGELOG.md`: one entry under `## [Unreleased]`, not a scope entry — inferred
- Not touched: `crates/spindle-cli/src/deploy.rs`, `ticks.rs`, `crates/spindle-host/src/host.rs`,
  the 12 other callers of `Host::component` — cited

Shared in wave 48, beside `story:deploy-launches-any-model` and `story:kpi-ratchet-check`:

- `crates/spindle-cli/src/cli.rs`: this story edits the `run` help and `RunComponent`
  (`:326-340`, `:1199-1211`); `story:deploy-launches-any-model` the `Deploy` help (`:824-826`),
  about 500 lines away. Separate hunks.
- `website/docs/reference/cli.md`, generated: this story changes the `run` section, the deploy
  story the `deploy` section; the deploy story, merged second, regenerates it.
- `CHANGELOG.md`: one entry from each of the three stories.
- `AGENTS.md`: this story the `spindle-cli` row (`:40`); `story:kpi-ratchet-check` adds a new
  `crates/spindle-kpi/` row after the `crates/spindle-kpi-api/` row (`:42`) and does not edit row
  40.
- `Cargo.lock`: not touched; no dependency is added.
- Merge order: this story first, then `story:deploy-launches-any-model`, then
  `story:kpi-ratchet-check`.

## Delivered

Wave 48, unit U1, merged into wave/48 at d9fa30f5e (unit caa6ca01d, adversary merge a629237ce of ddb31218f, round 2 2ce3ba050). The adversary's red case: a `run --component` process blocked in an external call ignored SIGTERM until the call returned (up to 30 s), past the process launcher's 5 s grace, so a stop under `deploy` would kill it and leave its state directory behind.

Changed from the plan, during the wave:

- `Calls::giving_up_when` (`crates/spindle-cli/src/calls.rs`): a call under way checks the run's signal flag every 10 ms and is given up on SIGINT or SIGTERM; its command fails as undecided, as on a failed call, and the run exits 130 or 143.
- The `run` help says that under `--component` a view read waits behind a call too: the component answers reads on the thread that runs its commands.
- The served `run` keeps waiting for a call under way on a signal: its help promises the request under way finishes, and `deploy` launches `run --component` instances, not served runs.
- `Host::component_deciding` and `Host::component` share one private `open_component`; `answering()` in `main.rs` is shared by the served run and `run --component`.
- The adversary's relay fixture (`crates/spindle-cli/tests/fixtures/adversary-w48-u1-relay`) shows a cause reached through a link asked of its call once, a call slower than a peer's 10 s settle failing only that request, and a call that never answers timing out with both processes running on. `adversary_w48_u1::a_call_slower_than_a_peers_settle_fails_only_that_request` runs 12.5 s.
