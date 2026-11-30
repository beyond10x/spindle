---
format: aep.planning-md/3
id: story:deploy-launches-any-model
kind: story
status: implemented
title: deploy launches every instance of any specification with run --component
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
- depends_on: story:periodic-bindings-in-run
- depends_on: story:run-component-answers-external-causes
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/deploy.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w48_u2.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/deploy.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: examples/placements/rally-processes.toml
- confidence: cited
  path: website/docs/reference/cli.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T19:52:03Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T19:52:04Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-30T01:33:22Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# deploy launches every instance of any specification with run --component

## Outcome

`deploy` launches each placed instance as `b10x-spindle run <spec> --environment <file>`, its
component in `SPINDLE_COMPONENT`, instead of `play <spec> --environment <file>`
(`crates/spindle-cli/src/deploy.rs:57-62`, `"play"` at `:58`). Every instance then runs under
`run --component`'s contract: its periodic bindings started from the placement's settings, a
request held until every link is up, and nothing rally-specific. Telemetry, the ingress settings
and the token guard stay as they are (`crates/spindle-cli/src/cli.rs:321-325`; the earlier citation
`cli.rs:255-261` was stale).

"Any specification", exactly: any whose placed components the environment admits, with
`channel = tcp`, and whose external causes, where it declares any, are each bound to an
`[http.<name>]` call. `deploy` still refuses an environment with a `[seed]` or a `[decisions]`
table (`deploy.rs:43-44`) and passes no `--decisions` or `--answer-default`, so a deployed instance
answers only the causes bound to a call (once `story:run-component-answers-external-causes`, merged
first, lets `run --component` answer them); a component with a cause bound otherwise exits 1, "this
host answers no external cause". The `Deploy` help says so.

A deployed rally no longer opens or plays a match (D2, decided B): its table instance gets the
setting `host_context_match_id = "rally"`, ticks once a second, and each tick is refused
`no-such-match` until a `rally.table.OpenMatch` reaches the table's ingress. The observe page's
board stays empty where `play` played a match to a winner.

Lines are read at a6657c3fa (`wave/48`).

## Why

The epic's gap: "`deploy` launches every instance as `play --component`"
(`.engineering/planning/epic/split-run.md:52`), and its outcome "`deploy` runs a placement of a
specification other than rally" (`:93`). `play --component` is the rally example's command: the
component that accepts `rally.table.OpenMatch` opens a match, starts its tick with `--match-id`,
draws `MatchState` after each tick and ends every process once a side has won
(`crates/spindle-cli/src/component.rs:169-181`, `:399-412`, `:426-438`). Another specification
already starts under it, since those parts apply to no component of it, but it runs under a
contract written for rally: no periodic binding starts, and the ingress answers before the links
are up (`link(..., true, ...)`, `:385-391`). `run --component` is the command for any
specification (`story:run-one-component`), and since wave 46 it starts the periodic bindings a
component hosts from the settings `host_context_<field>` (`component.rs:226-230`).

## Decisions

- D1: the arguments are `run <spec> --environment <file>`, the one change `"play"` to `"run"` at
  `deploy.rs:58`. No `--component` argument: the process launcher sets `SPINDLE_COMPONENT`
  (`crates/spindle-target/src/process.rs:25`, set at `:422`) and `SPINDLE_LISTEN` (`:27`, `:427`),
  which `run --component` reads (`cli.rs:1205`, `:1239`), as it reads `SPINDLE_SETTING_LINK_WITHIN`
  (`:1248`). The control process still gives a component reached over the network the settings
  `ingress` and `ingress_token` (`crates/spindle-control/src/control.rs:682-683`), which
  `run --component` requires (`component.rs:205-219`). `deploy` keeps refusing a `[seed]` and a
  `[decisions]` table (`deploy.rs:43-44`) and has no answer flag (`cli.rs:847-858`: `--environment`,
  `--placement`, `--port`). The `Deploy` help's launch sentence (`:824-826`) names `run`, and its
  sentence on the refused tables (`:844-846`) adds that an instance answers only the external causes
  the environment binds to an `[http.<name>]` call.
- D2 (B, decided): `examples/placements/rally-processes.toml` gives its `rally-table-0` instance
  `settings = { host_context_match_id = "rally" }`. Under `run --component` nothing opens a match;
  rally's `tick` takes its `match_id` from the host context (`examples/rally/ess/components.yaml:64-66`),
  so without the setting the tick is not started and one stderr line says so (A). With it the
  table ticks once a second (`components.yaml:51-54`), and each tick before a `rally.table.OpenMatch`
  is refused `no-such-match` (`examples/rally/ess/domains/table.yaml:141-151`). Checked: wave 46
  states this (`story:periodic-bindings-in-run` D6) and tests it, for the served run in
  `crates/spindle-cli/tests/spindle-cli/adversary_w46_u1.rs:193-203` and for `run --component` in
  `run_component.rs:515-520`; a refused tick goes to the instance's stderr
  (`component.rs:601-609`) and is kept as a dead letter (`story:refused-ticks-in-dead-letters`,
  draft). What follows: a deployed rally plays no match until one is opened at the table's ingress,
  whose token `deploy` does not print (`control.rs:391`, `:518`); the observe page's board stays
  empty where `play` played a match.
- D3: this story `depends_on story:run-component-answers-external-causes`. Its Outcome and the
  `Deploy` help sentence `deploy_help_names_run` accepts (an instance answers only the external
  causes the environment binds to an `[http.<name>]` call) rely on the sibling's behaviour: until
  it is merged, `run --component` answers no external cause at all. Neither rally
  (`examples/rally/ess`) nor the `notes` fixture (`crates/spindle-control/tests/fixtures/notes`)
  declares an external cause, so no case here needs one answered. Both run in wave 48; this story
  merges after the sibling.
- D4: `docs/design/observe.md:384` ("`play` and a deployed component read `MatchState` on each
  tick") is corrected: `play` reads it, a deployed component does not. The same claim in the doc
  comment of `Host::view_uncounted` (`crates/spindle-host/src/host.rs:2487`) is left as it is.
- D5: the status rows do not change. The row of the control process
  (`crates/spindle-docs/src/status.rs:562-568`) stays true. The rally row "Three processes"
  (`status.rs:366-372`, `website/docs/status.md:60`: "Three b10x-spindle play --component
  processes ... play a match to a winner") does not go through `deploy`: its test,
  `processes.rs::a_match_between_three_processes_ends_with_a_winner` (`:283`), builds its own
  launch plans with `play` arguments (`crates/spindle-cli/tests/spindle-cli/processes.rs:230-241`,
  used at `:250`), not `deploy.rs:57-62`, so the row and its test stay true and unchanged.

## Acceptance

Cases in `crates/spindle-cli/tests/spindle-cli/deploy.rs`, started as
`the_ui_is_served_from_the_binary` starts `deploy` (`:83-130`), each wait bounded by a constant of
at most 20 s, not `STARTUP` (`:17`, 60 s, the runner's own kill), and each case ending within
60 s.

Instance states are read from `GET /api/deployment` (`crates/spindle-control/src/lib.rs:45`), which
carries no samples; telemetry samples are read from `GET /__spindle/metrics` (`lib.rs:49`), where an
instance has sent at least one sample once a series carries its id as the label `placement`.

- `deploy_runs_a_second_specification` (D1): a placement of the `notes` fixture, `pad-0` and
  `shelf-0` on one `Process` target, written by the test, with
  `crates/spindle-control/tests/fixtures/loopback.toml`. `/api/deployment` lists both instances
  as running; `/__spindle/metrics` carries a series labelled `placement="pad-0"` and one labelled
  `placement="shelf-0"`; `GET /api/views/pad/notes.pad.AllNotes` answers `200` (`pad`'s ingress
  answers once its link to `shelf` is up); and each child process of `deploy`, found from `/proc`
  as `adversary_control.rs:21-40` finds them, has `run` as its first argument in
  `/proc/<pid>/cmdline`. That last check fails before the change (`play`); the rest is a guard,
  since `play --component` runs `notes` too.
- `rally_still_deploys` (D1, D2): with `examples/placements/rally-processes.toml`,
  `/api/deployment` lists the three rally instances as running and `/__spindle/metrics` carries a
  series for each of their ids; read at least 2 s after all three appear there, `GET
  /api/views/rally-table/rally.table.MatchState` holds no match `rally`. Under `play` the table
  opens `rally` itself (`component.rs:399-407`), so this case fails before the change. The
  placement's `rally-table-0` instance alone carries `host_context_match_id = "rally"`.
- `deploy_help_names_run` (D1): the output of `b10x-spindle deploy --help`, every run of
  whitespace collapsed to one space before matching, contains "`b10x-spindle run <spec>
  --environment <file>`" and "answers only the external causes the environment binds to an
  `[http.<name>]` call", and does not contain "`b10x-spindle play <spec>".
- D4, checked in review: `docs/design/observe.md` no longer says that a deployed component reads
  `MatchState` (no line matching "deployed component read").
- Unchanged and passing: `deploy::the_ui_is_served_from_the_binary`,
  `adversary_control::deploy_serves_when_tmpdir_is_long` and
  `adversary_control::deploy_ended_by_sighup_leaves_no_instance_running`, the deploy refusals in
  `seed.rs:826` and `decisions.rs:965`, and `crates/spindle-control/tests/spindle-control`.
- `task docs-check` passes with `website/docs/reference/cli.md` regenerated; `cargo clippy
  --workspace --all-targets -- -D warnings` passes.
- Budget: everything listens on loopback; no case makes a network request off loopback or a model
  call. The test step of `task check` stays within 120 s; the report names the time of each new
  case.

## Scope

Lines read at a6657c3fa (`wave/48`). Every line is **cited** (read from the story or the tree) or
**inferred** (a reading that could be wrong).

- `crates/spindle-cli/src/deploy.rs`: the launch arguments `:57-62` — cited
- `crates/spindle-cli/src/cli.rs`: the `Deploy` help, launch sentence `:824-826` and
  refused-tables sentence `:844-846` — cited
- `crates/spindle-cli/tests/spindle-cli/deploy.rs`: the new cases — cited
- `examples/placements/rally-processes.toml`: the `rally-table-0` setting (D2) — cited; also read
  by `story:kubernetes-render` (draft), whose rendering gains that setting — inferred
- `docs/design/observe.md:384` (D4) — cited
- `website/docs/reference/cli.md`, generated by `task docs-generate` (the `deploy` section) — cited
- `CHANGELOG.md`: one `### Changed` entry under `## [Unreleased]`, not a scope entry — inferred
- Read, not changed: `crates/spindle-cli/src/component.rs`, `crates/spindle-target/src/process.rs`,
  `crates/spindle-control/src/control.rs`, `crates/spindle-host/src/host.rs`,
  `crates/spindle-docs/src/status.rs` — cited
- Not touched, though stale since wave 46: `website/docs/concepts/observe.md:129-130` ("no served
  run starts a periodic binding yet") — cited

Shared in wave 48, beside `story:run-component-answers-external-causes` and
`story:kpi-ratchet-check`:

- `crates/spindle-cli/src/cli.rs`: this story the `Deploy` help (`:824-826`, `:844-846`);
  the external-causes story the `run` help and `RunComponent` (`:326-340`, `:1199-1211`).
  Separate hunks.
- `website/docs/reference/cli.md`, generated: regenerated after merging onto the external-causes
  story.
- `CHANGELOG.md`: one entry from each of the three stories.
- `Cargo.lock`: not touched.
- Merge order: `story:run-component-answers-external-causes`, then this story, then
  `story:kpi-ratchet-check`.

## Delivered

Wave 48, unit U2, merged into wave/48 at bd45cddb7 (unit d95ca34dc, adversary merge 3c5071c1d of 3f204818a). The adversary's case: a deployed instance whose external cause is bound to an `[http.<name>]` call exited 1 on the unit alone; it holds once U1 is merged beneath it, as the plan's merge order has it.

Changed from the plan, during the wave:

- The second-specification and rally cases wait for one telemetry sample per instance on `/api/stream`, not on `/__spindle/metrics`: under `run` an idle instance counts nothing, so its metrics page has no series. `/__spindle/metrics` is still read where something is counted (`pad-0` after the `AllNotes` read, `rally-table-0` from its refused ticks).
- Pre-existing, filed as a draft: an instance that exits at start shows only `Exited` on `/api/deployment`, with no exit code or stderr line, and its console log is removed with deploy's work directory (`crates/spindle-control/src/control.rs:785`).
