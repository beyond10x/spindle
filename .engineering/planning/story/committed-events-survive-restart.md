---
format: aep.planning-md/3
id: story:committed-events-survive-restart
kind: story
status: implemented
title: Events committed before a crash are delivered after the restart
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
- depends_on: story:events-read-from-store
- depends_on: story:command-with-unpublished-event-served
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-channel
- confidence: cited
  path: crates/spindle-channel/src/endpoint.rs
- confidence: cited
  path: crates/spindle-channel/src/outbox.rs
- confidence: cited
  path: crates/spindle-channel/tests/spindle-channel/channel.rs
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/src/database.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/restart/domains/archive.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/restart/domains/desk.yaml
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/restart/system.yaml
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/postgres.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/postgres/split_restart.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/run_component.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/split_restart.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/split_restart/adversary_w54_u3.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-host
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/host/rows.rs
- confidence: cited
  path: crates/spindle-kernel/src/contract.rs
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: cited
  path: crates/spindle-kernel/src/state_move.rs
- confidence: cited
  path: crates/spindle-kernel/src/store.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/log_streams.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
- confidence: cited
  path: crates/spindle-store
- confidence: cited
  path: crates/spindle-telemetry/src/kernel.rs
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs
- confidence: cited
  path: website/docs/concepts
- confidence: cited
  path: website/docs/concepts/components-and-bindings.md
- confidence: cited
  path: website/docs/reference/cli.md
- confidence: cited
  path: website/docs/status.md
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T16:58:56Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-30T16:58:56Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-12-01T09:11:00Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# Events committed before a crash are delivered after the restart

## Outcome

A `run --component` process that keeps its state across runs delivers, after a restart, every
event its store committed before a crash whose `at_least_once` envelopes were not acknowledged.

- `run --component` takes `--state <dir>` where `store.durable` is bound to `sqlite`. The
  directory holds the component's file `<component>.sqlite` and is locked as a served run locks
  its directory. Where `store.durable` is bound to `postgres`, the component's tables are opened
  from the `database_*` settings, as a served run opens them. Without `--state`, a SQLite store
  stays in a temporary directory, as today, and nothing is replayed (D1).
- The component's store keeps one delivery cursor in its own log, beside the egress cursor: the
  store position up to which every `at_least_once` envelope the component sent was acknowledged
  (D3).
- On start, once every link is up and before the ingress reads ready or a tick starts, the
  component reads the events committed after the cursor (`Store::events_after`, from
  `story:events-read-from-store`) and stages them again for its `at_least_once` bindings only
  (D2). It sends them, waits until they settle, and saves the cursor. Events no component
  publishes are skipped, as `Host::execute` skips them
  (`story:command-with-unpublished-event-served`).
- The semantics stay at least once. A bound command can run twice if a crash falls between its
  acknowledgement and the cursor's save. The receiver recognises a duplicate by the command's own
  identity (`crates/spindle-channel/src/endpoint.rs:55-57`). An `at_most_once` event committed and
  not yet sent before a crash is lost, as its delivery allows.
- Pending periodic ticks are not kept: ESS's periodic profile declares `lifetime: host_instance`,
  "a new host instance is a new activation" (`crates/spindle-timer/src/lib.rs:31`). The help of
  `run` and the concepts page say so.

Every line reference is read at 33363af34.

## Why

The epic promises it: "An event committed before a SIGKILL of its sender is delivered after the
sender restarts" (`.engineering/planning/epic/split-run.md:92`, outcome at `:24-26`).
`story:run-one-component` left durable split state to this story (its D6,
`.engineering/planning/story/run-one-component.md:107-108`).

What is there today:

- The outbox is memory. Its documentation leaves recovery to "the producer's log, which replays
  the events of every durable position that was not yet sent"
  (`crates/spindle-channel/src/outbox.rs:10-12`). Nothing replays.
- `run --component` cannot keep state across runs:
  - `--state` conflicts with `--component` (`crates/spindle-cli/src/cli.rs:1300-1301`).
  - The store lives in a temporary directory removed at the end
    (`crates/spindle-cli/src/component.rs:187`, `:228`).
  - A component bound to `postgres` is refused, because `open_component` supplies no stores
    (`crates/spindle-host/src/host/component.rs:515`, `crates/spindle-host/src/host.rs:1306-1316`).
- A sender's delivery ids restart at 1 in a new process
  (`crates/spindle-channel/src/endpoint.rs:55-57`). So the store position, not the id, is what a
  restart can resume from.
- A live run never redelivers an unacknowledged envelope. No caller of `Sender::redeliver`
  exists outside `spindle-channel`, as `website/docs/concepts/components-and-bindings.md:43-44`
  says. A restart is the only redelivery.
- The commit happens before the send in one call: `held.sink.executed` at
  `crates/spindle-host/src/host.rs:2778`, then publish, `mark_durable` and `flush` at `:2790-2821`.
  A crash between the two loses the envelope.

## Decisions

- D1 (default A): how a split component keeps state across runs.
  - A (default): `--state <dir>` with `--component` where `store.durable` is `sqlite`, and the
    component's PostgreSQL tables where it is `postgres`.
    - SQLite: `<dir>/<component>.sqlite`, the directory created `0700` and locked by
      `state_lock::directory` (`crates/spindle-cli/src/state_lock.rs:27`), as
      `crates/spindle-cli/src/serve.rs:364-370` does.
    - PostgreSQL: one store opened as `database::stores` opens them
      (`crates/spindle-cli/src/database.rs:182-210`), for this component only, with its fit check.
      `database_lease` with `--component` exits 1 before anything listens, naming the setting.
      Several writers stay with a served run.
    - `--state` where `store.durable` is not `sqlite` exits 1 before anything listens, naming
      `--state` and the binding.
    - This supersedes `story:run-one-component` D6. `play --component` and `deploy` keep
      temporary state.
  - B: SQLite only, PostgreSQL in a later story. The epic names both stores, and the PostgreSQL
    lane exists for this.
- D2 (default A): which bindings a restart replays.
  - A (default): `at_least_once` only. A new `Sender::restage` stages an event's envelopes for the
    `at_least_once` routes to a component that does not run here, and none for `at_most_once`
    ones. It skips, without an error, an event its component does not publish. `Sender::publish`
    (`crates/spindle-channel/src/endpoint.rs:127-192`) is unchanged. An `at_most_once` event
    committed and not sent before a crash is lost.
  - B: also replay `at_most_once` events committed and not yet sent. To stay at most once, this
    needs a cursor saved before every send, which is one store write per command before its
    envelopes leave.
- D3 (default A): the cursor.
  - A (default): one cursor per component, kept in its own log:
    - Storage: the reserved stream `spindle:log` `delivered` of the `LogStore`, beside `egress:`
      (`crates/spindle-kernel/src/sqlite.rs:118-125`, `:939-971`, `:1050-1055`). Both SQLite and
      PostgreSQL use it.
    - API: new `Store::delivery_position() -> Option<u64>` and `Store::delivered(position)`. The
      defaults refuse, as the egress pair does (`crates/spindle-kernel/src/store.rs:557-577`). The
      memory store keeps it in memory. Every wrapper forwards it.
    - When it is saved: after a call of the remote host settles, if the component published since
      the last save and its sender holds nothing staged and nothing unacknowledged
      (`Sender::staged`, `Sender::unacknowledged`, `endpoint.rs:330-348`). The value is
      `Store::events_head` at that point.
    - Cost: one head read and one append per settled call that published. Nothing changes in how
      an envelope carries its position.
  - B: one cursor per binding, with the store position carried on each envelope in flight
    (`endpoint.rs:44-47`) and saved per acknowledgement. This changes the sender's bookkeeping.
    It buys nothing while a closed link ends the process (D5): no binding progresses while
    another's peer is gone.
  - C: reuse `egress_position` under a reserved call name. That ties delivery to the egress
    cursor of an `[http.<name>]` call, a namespace the environment owns.
- D4 (default A): a store that holds no cursor yet.
  - A (default): the first start saves the head as the cursor and replays nothing. Such a store
    was written by a served run, whose bindings ran in process, or by a release before this one.
    Replaying it from 0 would run every bound command again.
  - B: replay from position 0.
- D5 (default A): the processes linked to one that crashed.
  - A (default): no relink. A peer whose link closes still exits 1 naming the peer
    (`story:run-one-component` D7; `crates/spindle-host/src/host/component.rs:411-434`). A second
    link from a peer is still refused (`:698-699`). "Restart" means the linked processes restart
    on their states too, and the cases restart both.
  - B: a component accepts a new link from a peer whose link closed and goes on. That resets
    the per-link `sent` and `settled` counts the settling relies on (`:88-89`, `:254-266`). It is
    its own story, which is not drafted.
- D6 (default A): which runs replay.
  - A (default): only `run --component`.
  - B: a served run as well, which has the same window between commit and in-process delivery.
    Its delivery path is the in-process receivers and `staged_by`
    (`crates/spindle-host/src/host.rs:1335-1351`, `:2808-2816`), and every served-run test would
    read a cursor. That would be a story of its own.
- D7 (default A): what runs in the PostgreSQL lane.
  - A (default): two cases, the cursor's store contract and one split restart. The lane's run took
    80-84 s of its 100 s bound (`AGENTS.md:193-195`), and each of its tests is held to 15 s
    (`Taskfile.yml:283`).
  - B: mirror every split case on PostgreSQL.

None of these changes a repository rule, a policy, a CI ruleset or a required check.

## Acceptance

A new fixture `crates/spindle-cli/tests/fixtures/restart/` (ESS-valid, compiled by the pinned ESS)
has two components:

- `desk` is reached over the network. It accepts `restart.desk.FileReport`, which creates a
  `Report` and emits `restart.desk.ReportFiled` (published).
- `archive` is in process. It accepts `restart.archive.KeepCopy` and `restart.archive.NoteCopy`,
  each a create keyed by `report_id`.
- Two bindings on `ReportFiled`: `keep-copy` (`at_least_once`) and `note-copy` (`at_most_once`).

Its environment binds `channel` to `tcp` and `store.durable` to `sqlite`.

Each process case starts `desk` and `archive` as `run --component` with `--state <dir>` each. Its
"sent but not run" step works as follows:

1. Stop `archive` with SIGSTOP.
2. Send one `FileReport` to `desk`'s ingress.
3. Wait until `desk`'s telemetry frame counts `FileReport` executed. That counter is recorded
   after the commit and before the flush (`crates/spindle-host/src/host.rs:2778`, `:2818`). The
   test binds `SPINDLE_TELEMETRY` and sets `SPINDLE_TELEMETRY_PERIOD_MS`.
4. SIGKILL both processes and restart both on the same directories.

A command "ran" is counted from the `{"ran", "cause", "outcome"}` lines `archive` prints, over all
its runs. Each case is bounded under 60 s, as `crates/spindle-cli/tests/spindle-cli/processes.rs`
bounds its own.

These cases count against the test step's 90 s ceiling, which `story:test-step-headroom` measures
on the integration commit with both stories merged. So each case is planned under 5 s:

- The processes run with `--link-within 5` and `SPINDLE_TELEMETRY_PERIOD_MS=20`.
- No case waits to see that something did not happen. The replay settles before `desk` reads
  ready, so a zero count is read at once after ready.
- No case waits through `SETTLE_WITHIN`: `desk` is killed while its call waits on the stopped
  `archive`.

Each line gives the planned time, which is inferred from the two starts of two processes each
case makes. The report gives the measured time from nextest's `PASS` line.

Gate test step (`check:the_tests_pass_within_the_budget`):

- `split_restart::an_unsent_event_is_delivered_after_restart`: after the step above, `KeepCopy`
  ran once in all. Planned under 4 s.
- `split_restart::an_unsent_at_most_once_event_is_not_sent_after_restart`: after the same step,
  `NoteCopy` ran zero times in all. Planned under 4 s.
- `split_restart::an_acknowledged_event_is_not_sent_again`: planned under 4 s.
  - One `FileReport` is answered, then `desk` is SIGKILLed. `archive` exits 1 naming `desk` (D5).
  - Both restart and `desk` reads ready, then a second `FileReport` is answered.
  - `KeepCopy` and `NoteCopy` each ran twice in all, once per report.
- `split_restart::a_state_without_a_cursor_replays_nothing` (D4): planned under 5 s, with three
  process starts.
  - A served `run --state <dir>` on an in-process environment answers one `FileReport` and stops.
  - `run --component desk --state <dir>` and `archive` on a fresh directory then link, and `desk`
    reads ready.
  - `KeepCopy` ran zero times in the split run.
- `split_restart::state_is_taken_with_component`: `run --component archive --state <dir>
  --link-within 1`, with no `desk` running, prints its `{"component", "listening", "peers"}` line,
  leaves `<dir>/archive.sqlite`, and exits 1 naming `desk`. Planned under 2 s.
  - Today it exits 2 naming `--state` and prints nothing on stdout
    (`crates/spindle-cli/src/cli.rs:1300-1301`). This is the case that fails before the change.
- `split_restart::a_held_state_directory_is_refused_with_component`: a second
  `run --component desk --state <dir>`, on a directory a running one holds, exits 1 naming the
  directory. Planned under 2 s.
- `split_restart::state_with_component_needs_sqlite`: `run --component pad --state <dir>` on
  `examples/environments/laptop-processes.toml`, with `store.durable` replaced by `memory`, exits 1
  before it listens, naming `--state`. Planned under 1 s.
- `run_component::a_served_flag_with_component_is_refused` is edited and stays a guard of the
  refusals that remain. It passes before and after the change. Planned time unchanged.
  - `--state` is removed by name from `REFUSED_WITH_COMPONENT`
    (`crates/spindle-cli/tests/spindle-cli/run_component.rs:1018-1053`). The array is one entry
    shorter; no fixed length is written (headroom leaves it untouched).
  - The first three flags of the process check (`:1062`) become `--port`, `--scenario` and
    `--http`.
- `run_component::ticks_restart_as_a_new_activation`: `run --help` states that a restart starts
  each periodic binding anew and keeps no pending tick, and that `--state` with `--component`
  keeps the component's state and replays its unacknowledged `at_least_once` events. In
  process, planned under 0.5 s.
- `channel::restage_stages_only_at_least_once_bindings` (spindle-channel binary, in process,
  planned under 0.5 s):
  - `Sender::restage` of an event bound by one `at_least_once` and one `at_most_once` route
    stages one envelope.
  - Restaging an event the component does not publish stages none and returns no error.
- Kernel, through a new `contract::DELIVERY_CASES` (each kernel case below is in process and
  planned under 0.5 s):
  - `log_streams::the_memory_store_keeps_its_delivery_cursor_as_the_contract_says`
  - `log_streams::the_sqlite_store_keeps_its_delivery_cursor_as_the_contract_says`
  - The contract itself: `None` before a save, the saved position after it, a later save wins.
- `log_streams::a_delivery_cursor_survives_a_reopened_sqlite_file`.
- `log_streams::a_delivery_cursor_is_no_published_event`: `events_after(0, usize::MAX)` answers
  the same events before and after a save.
- The existing `processes.rs`, `run_component.rs` (other than the change above), `split_causes.rs`
  and `deploy.rs` cases pass unchanged.

PostgreSQL lane (`task check:postgres`, `#[ignore]`d without `SPINDLE_TEST_DATABASE_URL`):

- `postgres::a_delivery_cursor_survives_on_postgres` (spindle-kernel binary): `DELIVERY_CASES` on
  PostgreSQL, and the cursor read back from a store opened again on the same tables.
- `postgres::split_restart::an_unsent_event_is_delivered_after_restart_on_postgres` (spindle-cli
  binary, a module under `postgres.rs` beside `replicas`):
  - The first case, with both components bound to `postgres` in one schema of the lane's
    database, isolated (no `database_ca`), and no `--state`.
  - It ends within the lane's 15 s per test.

Documents and budget:

- `task docs-check` passes with `website/docs/reference/cli.md` regenerated, and with
  `website/docs/status.md` and `website/data/status.json` regenerated for a new `shipped` item
  that names `split_restart.rs::an_unsent_event_is_delivered_after_restart`.
- `task check` passes. Its test step ends within 120 s and no test runs over 60 s. Each new case
  is timed, and a case over 5 s is named with its time in the report.
- The report sums the new cases' measured times: about 22 s of thread time is planned for the
  gate step's eight threads. The step is measured on the integration commit against headroom's
  90 s ceiling.
- `task check:postgres` passes. Its run ends within 100 s and each test within 15 s. The report
  gives the lane's run time before and after.

## Scope

Every line is read at 33363af34 and is **cited** (read in the tree) or **inferred** (a reading
that could be wrong).

- **Primary surface:** the start of a split component (the replay) and the save of its cursor,
  in `crates/spindle-host/src/host/component.rs`. Cited.
- **`crates/spindle-host/src/host/component.rs`:**
  - `open_component` `:484-538`: `Stores` passed in for PostgreSQL, through a new public
    constructor beside `Host::component` `:455-463` and `Host::component_deciding` `:471-480`,
    both kept. Cited.
  - A new `Host::replay_unsent`: cursor read, `events_after` pages, `Sender::restage`,
    `mark_durable`, `flush`, `settle_remote` waiting, then the save. Inferred.
  - `settle_remote` `:811-820`: the cursor save after a settled call (D3). Cited.
  - `link` `:606-638` and `accept` `:649-716`: read, not changed (D5). Cited.
- **`crates/spindle-host/src/host.rs`:**
  - `Host::execute` `:2790-2821`: marks the component as published since the last save. Cited.
  - The `Component` struct `:912-924` gains that mark. Cited.
  - `Supplied` `:830` forwards the two cursor methods. Inferred.
  - `published_anywhere` (`:2793`) is reused by the replay. Cited.
- **`crates/spindle-host/src/host/rows.rs:367`** (`Counted`): forwards the two cursor methods.
  Inferred.
- **`crates/spindle-channel/src/endpoint.rs`:** a new `Sender::restage` beside `publish`
  `:127-192`. `publish`, `flush` `:229-255` and the `Receiver` `:454-519` are unchanged. Cited.
- **`crates/spindle-channel/src/outbox.rs:10-12`:** the doc names the component's delivery cursor
  as what replays. Cited.
- **`crates/spindle-kernel/src/store.rs`:**
  - The trait methods beside the egress pair `:557-577`. Cited.
  - `MemoryStore` `:1406`. Cited.
  - `Spelled` `:965`. Cited.
- **`crates/spindle-kernel/src/sqlite.rs`:** the `delivered` stream constant beside `:118-125`,
  and its impl beside `:939-971` in `impl Store for LogStore` `:684`. PostgreSQL shares it.
  Cited.
- **`crates/spindle-kernel/src/contract.rs`:** `DELIVERY_CASES` beside `DEAD_LETTER_CASES`
  `:141-145`. It is kept out of `CASES` `:39`, so the IndexedDB store, which runs `CASES` alone,
  needs nothing. Cited.
- **`crates/spindle-telemetry/src/kernel.rs:85`** (`CountingStore`): forwards the cursor methods.
  Inferred.
- **`crates/spindle-cli/src/cli.rs`:**
  - `"state"` leaves the `RunComponent` conflicts `:1300-1301`. Cited.
  - Its help `:1293-1296`. Cited.
  - The `run --component` help `:341-379` (state `:373-375`, a restart, ticks). Cited.
  - The `--state` help `:403-410`. Cited.
- **`crates/spindle-cli/src/main.rs:278-306`:** the dispatch passes `state` to
  `component::Linking`. Cited.
- **`crates/spindle-cli/src/component.rs`:**
  - `Linking` `:34-43` gains the state. Cited.
  - `Admitted` `:78-83` and `admit` `:152-211`: state directory, lock or PostgreSQL stores in
    place of the temporary directory `:187-193`; the drop at `:228`. Cited.
  - `link` `:361-442`: the replay between the end of linking `:433` and `ingress.linked()`
    `:434-436`, only where the state is kept. Cited.
  - `run` `:271-321`. Cited.
- **`crates/spindle-cli/src/database.rs:182-210`:** a one-component form of `stores`, and the
  `database_lease` refusal. Inferred.
- **Read only:**
  - `crates/spindle-cli/src/state_lock.rs:27`. Cited.
  - `crates/spindle-cli/src/serve.rs:364-370`, `:398-420`. Cited.
  - `crates/spindle-timer/src/lib.rs:31`. Cited.
- **New tests:**
  - `crates/spindle-cli/tests/spindle-cli/split_restart.rs`, with `mod split_restart;` in
    `crates/spindle-cli/tests/spindle-cli/main.rs` after `:129`. Inferred.
  - `crates/spindle-cli/tests/spindle-cli/postgres/split_restart.rs`, with `mod split_restart;`
    beside `mod replicas;` at `crates/spindle-cli/tests/spindle-cli/postgres.rs:20`. The lane's
    filter `test(~postgres::)` (`Taskfile.yml:277`) selects it. Cited.
  - The fixture `crates/spindle-cli/tests/fixtures/restart/`. Inferred.
  - Changed: `crates/spindle-cli/tests/spindle-cli/run_component.rs:1013-1122`, where the
    `--state` entry is removed by name and the docs at `:1013-1017` and `:1055-1058` follow.
    Cited.
  - New cases in `crates/spindle-channel/tests/spindle-channel/channel.rs`. Inferred.
  - New cases in `crates/spindle-kernel/tests/spindle-kernel/log_streams.rs` (beside `:120-135`
    and `:191-210`). Cited.
  - `crates/spindle-kernel/tests/spindle-kernel/postgres.rs` (beside `:895-904`). Cited.
- **Documents:**
  - `AGENTS.md:25` (kernel row: the delivery cursor), `:27` (channel row: `restage`), `:32` (host
    row: the replay) and `:40` (cli row: `--state` with `--component`). Cited.
  - `website/docs/concepts/components-and-bindings.md`: the `lifetime` row in the table `:28-34`,
    and a restart paragraph after `:41-46`. Cited.
  - `website/docs/reference/cli.md`, regenerated. Cited.
  - `crates/spindle-docs/src/status.rs` (a new item), `website/docs/status.md` and
    `website/data/status.json`, regenerated. Inferred.
  - `CHANGELOG.md` `[Unreleased]` `:7`, `### Added` `:9`. Cited.
- **Not in this story:**
  - Relinking a live peer (D5 B).
  - Replay in a served run (D6 B).
  - `at_most_once` replay (D2 B).
  - Escalation events, which no store holds (`crates/spindle-cli/src/cli.rs:336-337`,
    `crates/spindle-host/src/host.rs:3109-3142`).
  - `deploy` passing a state directory.
  - `database_lease` with `--component`.
- **Wave-54 collisions:**
  - `story:front-ingress`, inferred:
    - `crates/spindle-cli/src/cli.rs`, where `--front` likely joins the same `RunComponent`
      conflicts list `:1300-1328`.
    - `crates/spindle-cli/src/main.rs` dispatch.
    - `REFUSED_WITH_COMPONENT` in `run_component.rs:1018-1053`.
    - `crates/spindle-cli/tests/spindle-cli/main.rs` mod lines.
    - The `spindle-cli` row `AGENTS.md:40`, one long line both edit.
    - `website/docs/reference/cli.md`, regenerated by whichever lands second.
    - `CHANGELOG.md`.
  - `story:test-step-headroom`. The coordinator set the merge order: headroom merges first, and
    this unit rebases onto `wave/54` after that merge and before its adversary round. The shared
    surfaces, each cited:
    - `crates/spindle-host/src/host/component.rs`:
      - Headroom edits `:59-63` (`WRITE_WITHIN`, `SETTLE_WITHIN`) and their use at `:909-922`
        inside `settle_links`.
      - This story edits `settle_remote` `:811-820` (the cursor save).
      - The replay's wait goes through `settle_links` and its settle bound. After the rebase it
        uses whatever setting headroom gives that bound, and declares no bound of its own.
    - `crates/spindle-cli/src/cli.rs`, the `RunComponent` conflicts list `:1300-1328`:
      - this story removes `"state"` (`:1301`);
      - headroom adds no `run` flag (its D2) and leaves this list untouched.
    - `REFUSED_WITH_COMPONENT` (`crates/spindle-cli/tests/spindle-cli/run_component.rs:1018`): only this story
      edits the array (headroom leaves it untouched, its D2). It removes the `--state` entry by name, so it rebases
      onto any length.
    - `Linking` (`crates/spindle-cli/src/component.rs:34-43`) and its literals in
      `crates/spindle-cli/src/main.rs:289-300` (`run`) and `:412-418` (`play`): this story adds
      `state`, headroom adds `settle_within`, both beside `link_within`; resolved by the rebase.
    - `crates/spindle-cli/tests/spindle-cli/run_component.rs`: this story edits `:1013-1122` and
      adds `ticks_restart_as_a_new_activation`; headroom appends
      `a_component_reads_its_settle_bound_from_the_setting`.
    - `website/docs/reference/cli.md`, regenerated after the rebase.
    - `kpi/baseline/test.json` `test.workspace.step_ms` and the step's 90 s ceiling, which headroom
      measures with this story's cases included (Acceptance).
  - `story:kpi-take-refuses-an-empty-measurement`: `CHANGELOG.md` only. Inferred.
  - With `front-ingress` and `kpi-take-refuses-an-empty-measurement`, whichever lands second
    rebases.

## Delivered

Wave 54, unit U3, merged into wave/54 at e560aa6ed and d87a72daf (unit 324150e9d, wave/54 merged in at ae376862c, adversary cases af6e16b25 merged at 4d3464a39, round 2 e445b24d8, round 3 399cc0234). `run --component` keeps state with `--state <dir>` (SQLite) or the component's own PostgreSQL tables from the `database_*` settings; `database_lease` is refused with `--component`. Each component keeps one delivery cursor in its own log, saved once a call settles with nothing staged or unacknowledged; on start, `Host::replay_unsent` reads the committed events after the cursor and stages the `at_least_once` envelopes again through `Sender::restage`, waiting through the settle bound of `story:test-step-headroom`. A store with no cursor saves its head and replays nothing. When one linked process crashes both restart. The event read-back skips every reserved `spindle:log` stream except `published`.

The adversary found one red case: a served run between two split runs on one state directory delivered in process without moving the cursor, so the next split run replayed its event and an `at_least_once` command ran twice. Round 2 keeps the cursor of a store that holds one at its head in a served run, drops the cursor on `state move` (positions are renumbered there), and documents that the whole backlog settles under one `settle_within` bound. Three green adversary cases hold the settle check, a second restart and the `database_lease` refusal.

The wave's local gate then failed `postgres::split_restart::an_unsent_event_is_delivered_after_restart_on_postgres` once (KeepCopy ran 0 times). Cause: PostgreSQL's feed hides events committed after a write transaction still open anywhere on the server, and a feed read waits only for its own process's writes; a restarted component had made none, so while another test held a transaction open its replay read an empty feed and reported ready. Round 3 writes the cursor again before the replay reads, so the read waits for every earlier commit; the case holds a foreign write transaction open across the restart (red 3 of 3 before, green 10 of 10 after).

Changed from the plan, during the wave:

- The cursor is saved only after `replay_unsent` runs, so a run without kept state writes none; `play --component` still refuses `postgres`.
- `crates/spindle-store` does not exist; nothing was changed there.
- Two cases file a second report after their zero check.
- Egress cursors are still copied unchanged by `state move`; its module doc now says so.
- The workspace step skips two more tests (262): the two PostgreSQL cases run only in the PostgreSQL lane; the count is taken under `approval-record:wave54-approval`.
