---
format: aep.planning-md/3
id: story:run-reads-cloudspec-events-environment
kind: story
status: implemented
title: run reads the event delivery a generated Kubernetes deployment sets
relations:
- serves: vision:spindle
- informed_by: story:run-reads-cloudspec-environment
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-capability/src/environment.rs
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/cloudspec.rs
- confidence: cited
  path: crates/spindle-cli/src/egress.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w50_u1.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/cloudspec_environment.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/cloudspec_events.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/egress.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs/concepts/deployment-targets.md
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
- confidence: cited
  path: website/docs/reference/cli.md
- confidence: cited
  path: website/docs/status.md
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T04:18:37Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-30T04:18:38Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-30T08:23:33Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# run reads the event delivery a generated Kubernetes deployment sets

## Outcome

A served `b10x-spindle run` started by a cloudspec-generated Kubernetes deployment posts the
events the deployment names to the consumers it names, read from `CLOUDSPEC_ESS_*` variables, as
an `[egress]` entry and an `[http.<name>]` call of the environment document would post them, and
keeps its SQLite state in the directory `CLOUDSPEC_ESS_STATE_DIR` names, as `--state` would.

Two forms (D2): the single form, `CLOUDSPEC_ESS_EVENTS_URL`, `CLOUDSPEC_ESS_EVENTS` and an
optional `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS`, which cloudspec writes at 491d177fb; and the
several-consumers form, `CLOUDSPEC_ESS_EVENTS_CONSUMERS=<a>,<b>` with
`CLOUDSPEC_ESS_EVENTS_<NAME>_URL`, `_EVENTS` and an optional `_TIMEOUT_MS` per consumer, which
cloudspec proposed on 2026-11-30 (its story `ess-events-several-consumers`) and spindle accepted.
Each consumer is one call with its own egress lane per component: its own order, retry and saved
cursor, so a consumer that fails holds back only itself. Delivery is the existing egress
(`crates/spindle-cli/src/egress.rs:1-33`). Today `run` names each of these variables in one
stderr line and ignores it (`crates/spindle-cli/src/cloudspec.rs:27-33`, `:57-70`). Lines are
read at 49631a56b (`wave/49` closed).

## Why

cloudspec's generator states event delivery in its `ess_runtime` contract and writes it into the
runtime's Deployment as three variables (cloudspec 491d177fb,
`crates/cloudspec/src/generate/ess.rs:911-913`; the URL is `http://127.0.0.1:<port><path>` of a
part beside the runtime, the events a comma list of qualified names or `*`, the timeout 1 to
30000 ms, `ess.rs:914-915`). It refuses `events` without `state`: with `state` it mounts a volume
claim at `/var/lib/cloudspec/state`, sets `CLOUDSPEC_ESS_STATE_DIR` to it, runs one replica and
the Recreate strategy (`ess.rs:42`, `:88`). Spindle's egress keeps its cursor in the component's
store (`egress.rs:27-33`), so delivery needs that directory read as the state directory.

A consumer asked on 2026-11-30, through cloudspec, for one runtime to deliver to several parts
beside it, each with its own event list and none holding back another. Spindle's egress already
runs one lane per component and call (`egress.rs:17-22`, `:154-156`) and saves one cursor per
call (`egress.rs:286`, `:375`), so each consumer as its own call gives that.

Promised to cloudspec for 0.44.0. Spindle 0.43.0 reads the trusted-caller variables
(`story:run-reads-cloudspec-environment`); a pod generated with `events` or `state` starts on it,
names these variables on stderr and posts nothing.

## Decisions

- D1: where the variables are read. A: one more part of `crates/spindle-cli/src/cloudspec.rs`
  (`Variables::of`, `:54-70`), which already reads every `CLOUDSPEC_ESS_*` variable clap does not;
  the new variables join `ACTED_ON` (`:27-33`) so they leave the stderr line. B: clap `env` on
  `--state` (`cli.rs:389-394`). **A taken** for all of them, `CLOUDSPEC_ESS_STATE_DIR` included:
  `--state` means a file on `--stdin` and a directory on a served run (`cli.rs:389-392`), and a
  served run refuses `--state` where nothing keeps state in a file (`serve.rs:380-384`), which
  this variable must not do (D4). No value of these variables is printed in an error; a refusal
  names the variable.
- D2: the two forms, one table, read only by a run serving the whole specification over HTTP.

  | Variable | What `run` does with it |
  |---|---|
  | `CLOUDSPEC_ESS_EVENTS_URL` | the URL of the single consumer's call, method `POST`, no secret, no `ca_file` |
  | `CLOUDSPEC_ESS_EVENTS` | the single consumer's events: a comma list of qualified event names, or `*` |
  | `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS` | the single consumer's `timeout_ms`, 1 to 30000; 2000 when unset |
  | `CLOUDSPEC_ESS_EVENTS_CONSUMERS` | a comma list of consumer names, each `[a-z0-9]([a-z0-9-]*[a-z0-9])?` and at most 63 characters (a Kubernetes part name), none twice |
  | `CLOUDSPEC_ESS_EVENTS_<NAME>_URL`, `_EVENTS`, `_TIMEOUT_MS` | as the single form's three, for the consumer whose name upper-cased, `-` written `_`, is `<NAME>` |
  | `CLOUDSPEC_ESS_STATE_DIR` | `--state` of a served run where a component keeps state in `sqlite` (D4) |

  Refusals, all before anything is opened or listens:
  - exit 2 (clap's `ArgumentConflict`, as `main.rs:100-133` refuses the token): the single form
    and `CLOUDSPEC_ESS_EVENTS_CONSUMERS` both set; one of a consumer's `_URL` and `_EVENTS` without
    the other (the single form's two included), naming the missing variable; an empty list, an
    empty name, a name twice or a name outside the pattern; a timeout that is no integer from 1 to
    30000; any of these variables with `--stdin`, `--scenario` or `--component`, naming the
    variable and the flag.
  - exit 1: a URL the call refuses as an `[http.<name>]` URL is refused (`calls::Call::new`, `crates/spindle-cli/src/calls.rs:200-235`:
    `http://` off loopback, no host), with the variable named instead of the table.
  - exit 3 (as an `[egress]` refusal, `main.rs:1006-1015`): a name no component of the
    specification publishes; an event, `*` included, whose component keeps its state in `memory`
    (`egress.rs:142-148`).
  A `CLOUDSPEC_ESS_EVENTS_<NAME>_*` variable whose `<NAME>` the list does not name is named in the
  existing stderr line and ignored (`cloudspec.rs:99-122`).
- D3: how a consumer becomes a call. A: the run's egress plan (`egress::plan`, `egress.rs:102-200`)
  takes the consumers beside the environment: each consumer is an `HttpCall` (`POST`, its URL, its
  timeout) under the call name `cloudspec-events` for the single form and `cloudspec-events-<name>`
  for a listed consumer, and each event it names is one `Egress` (event, publishing component,
  call), resolved as `Environment::egress_of` resolves an `[egress]` entry
  (`crates/spindle-capability/src/environment.rs:347-370`); `*` is every event a component
  publishes. B: write the consumers into the parsed `Environment` (`egress` is one call per event,
  `environment.rs:107-110`, so two consumers of one event cannot be written). **A taken.** The
  document itself is not changed: `check_egress` and `HttpUnused` (`environment.rs:327-340`,
  `:372-396`) see only the document. The call name is the cursor's key (`egress.rs:286`, `:375`),
  so a consumer keeps its cursor across restarts as long as its name stays; a name with no saved
  cursor reads `0` (`crates/spindle-kernel/src/store.rs:557-559`) and posts from the start of the
  component's log, as a new `[http.<name>]` of the document does today. A document
  `[http.<name>]` named `cloudspec-events` or `cloudspec-events-<name>` while the variables name
  that call exits 2.
- D4: `CLOUDSPEC_ESS_STATE_DIR`. Where `store.durable` is bound to `sqlite`, a served run without
  `--state` keeps its state files in that directory, as `--state <dir>` does (the lock
  `spindle.lock` and one `<component>.sqlite` per component, `cli.rs:1146-1181`); `--state` given
  wins. Where nothing keeps state in a file (`memory`, `postgres`), the variable is named in the
  stderr line and ignored, so a memory binding stays memory; this departs from `--state`, which
  exits 1 there (`serve.rs:380-384`).
- D5: one event to several calls. A: allowed: a consumer's event may also be named by another
  consumer and by the document's `[egress]`; each call gets the event once, on its own lane. B:
  refused. **A taken**: lanes are per component and call (`egress.rs:154-156`), and cloudspec's
  consumers each name their own list, `*` included. This replaces the draft's acceptance line "an
  event named both by the variable and by the environment document's `[egress]` exits 2".
- D6: the help and the docs. `run --help`'s variable table (`cli.rs:23-34`) and
  `website/docs/concepts/deployment-targets.md:49-64` list the new variables and the call names of
  D3; the `[egress]` page of the docs states that a consumer from the variables posts as a
  document entry does.
- D7: the test environment. The gate's test step and the PostgreSQL and macOS lanes unset the five
  fixed names (`CLOUDSPEC_ESS_STATE_DIR`, `CLOUDSPEC_ESS_EVENTS_URL`, `CLOUDSPEC_ESS_EVENTS`,
  `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS`, `CLOUDSPEC_ESS_EVENTS_CONSUMERS`) as they unset the others
  (`Taskfile.yml:87`, `:211`, `:229`); the macOS line pinned in
  `scripts/gate-scripts.adversary-test.sh:275` follows. With `CONSUMERS` unset no per-consumer
  variable is read.

## Acceptance

Cases in a new module `crates/spindle-cli/tests/spindle-cli/cloudspec_events.rs`, each starting
`b10x-spindle run` on the fixture `tests/fixtures/ingress` with its binding
`tests/fixtures/ingress-http.yaml` (the egress tests' fixture, `egress.rs:5-9`, `:21-22`), an
environment binding `store.durable` to `sqlite` and no `[egress]`, and the variables set on its
own child's environment only. The consumer is the egress tests' webhook stub on 127.0.0.1
(`egress.rs:36-44`, `:134`), whose helpers the module reuses. Each case starts at most two runs and
waits on the egress tests' bounds (`STARTUP` 30 s, `DELIVERY` 10 s, `egress.rs:26-31`), which are
upper bounds on a wait, not its expected length. Time: the unit report names the measured time of
each new case from the test step's nextest output, and names every case over 5 s with its time;
no case runs over 60 s (nextest's `slow-timeout` kills it); the test step of `task check` stays
under its 120 s (60.0 s at 49631a56b's gate) and the unit report names the step's time before and
after.

- `the_single_form_posts_the_named_events`: `CLOUDSPEC_ESS_EVENTS_URL=http://127.0.0.1:<stub>/inbox`,
  `CLOUDSPEC_ESS_EVENTS=tasks.board.TaskOpened` and `CLOUDSPEC_ESS_STATE_DIR=<scratch>`, no
  `--state`: after `PUT /tasks/t1` and `POST /tasks/t1/close`, the stub receives one
  `spindle-egress/2` body, event `tasks.board.TaskOpened`, and no `TaskClosed`; `<scratch>` holds
  `board.sqlite`. Fails before: nothing is posted and the variables are named on stderr.
- `a_star_posts_every_published_event`: as the first with `CLOUDSPEC_ESS_EVENTS=*`: the stub
  receives `TaskOpened` then `TaskClosed`, in commit order.
- `the_state_directory_resumes_after_a_restart`: the first case's run, stopped with SIGTERM after
  the stub answered `TaskOpened` `200`; a second run on the same `CLOUDSPEC_ESS_STATE_DIR` closes
  the task: the stub receives `TaskClosed` and never `TaskOpened` a second time.
- `a_failing_consumer_holds_back_only_itself`:
  `CLOUDSPEC_ESS_EVENTS_CONSUMERS=audit,mirror`, `CLOUDSPEC_ESS_EVENTS_AUDIT_URL` to stub A,
  which answers `500`, `CLOUDSPEC_ESS_EVENTS_MIRROR_URL` to stub B, which answers `200`, both
  `_EVENTS=*`: stub B receives `TaskOpened` and `TaskClosed` while stub A has answered only `500`;
  once A answers `200`, it receives both, in commit order. Fails before.
- `each_consumer_resumes_after_its_own_position`: as the previous, stopped with SIGTERM while A
  still answers `500` and after B answered both; a run on the same state directory with A
  answering `200`: A receives `TaskOpened` and `TaskClosed`, B receives nothing more.
- `the_single_form_and_the_consumer_list_together_exit_2`, `a_consumer_without_its_events_exits_2`
  (`CONSUMERS=audit` and only `CLOUDSPEC_ESS_EVENTS_AUDIT_URL`: stderr names
  `CLOUDSPEC_ESS_EVENTS_AUDIT_EVENTS`), `the_single_form_half_set_exits_2` (only
  `CLOUDSPEC_ESS_EVENTS_URL`: stderr names `CLOUDSPEC_ESS_EVENTS`; then only
  `CLOUDSPEC_ESS_EVENTS`: stderr names `CLOUDSPEC_ESS_EVENTS_URL`), and
  `the_variables_with_stdin_scenario_or_component_exit_2`: for each of `run --stdin`,
  `run --scenario <file>` and `run --component <name>`, first `CLOUDSPEC_ESS_EVENTS_URL` and
  `CLOUDSPEC_ESS_EVENTS` set, then `CLOUDSPEC_ESS_STATE_DIR` alone: exit 2, stderr naming the
  variable and the flag, nothing listens (six runs, none of which listens; fails before: the
  variables are named on stderr and the run goes on); `a_document_call_named_like_a_consumer_exits_2`: the environment
  declares `[http.cloudspec-events]` for an `[egress]` entry and `CLOUDSPEC_ESS_EVENTS_URL` is set:
  exit 2, the call named.
- `the_state_flag_wins_over_the_variable`: `--state <a>` and `CLOUDSPEC_ESS_STATE_DIR=<b>`:
  `board.sqlite` is created in `<a>`, `<b>` stays empty. Passes before as well (the variable is
  ignored today): it pins D4's precedence, so an implementation that reads the variable over the
  flag is caught; the first case is the one that fails before.
- `a_state_directory_on_a_memory_binding_is_ignored`: the environment binds `store.durable` to
  `memory`, only `CLOUDSPEC_ESS_STATE_DIR=<b>` set: the run serves (`PUT /tasks/t1` answers
  `2xx`), stderr names `CLOUDSPEC_ESS_STATE_DIR` as ignored, `<b>` stays empty. Passes before as
  well (the variable is named as not acted on, `cloudspec.rs:54-70`): it pins D4 against
  `--state`'s exit 1 (`serve.rs:380-384`).
- `an_event_of_the_document_and_of_a_consumer_reaches_both`: the environment's `[egress]` posts
  `tasks.board.TaskOpened` to `[http.audit]` (stub A) and `CLOUDSPEC_ESS_EVENTS=tasks.board.TaskOpened`
  with `CLOUDSPEC_ESS_EVENTS_URL` to stub B: after `PUT /tasks/t1`, A and B each receive
  `TaskOpened` once.
- `an_unpublished_event_exits_3`: `CLOUDSPEC_ESS_EVENTS=tasks.board.Nothing`: exit 3 before
  listening, the event named. `a_memory_store_exits_3`: the environment binds `store.durable` to
  `memory`, `CLOUDSPEC_ESS_EVENTS=*`: exit 3; with `CLOUDSPEC_ESS_STATE_DIR` set as well, stderr
  names the variable as ignored before the refusal.
- `an_off_loopback_url_exits_1`: `CLOUDSPEC_ESS_EVENTS_URL=http://192.0.2.1/inbox`: exit 1,
  stderr names `CLOUDSPEC_ESS_EVENTS_URL` and `loopback`.
- Unit tests in `crates/spindle-cli/src/cloudspec.rs` (no process started): a timeout of `0`,
  `30001` and `x` is refused naming the variable; the single form without
  `CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS` plans its call with `timeout_ms` 2000, and with it set to
  `1500` with 1500, and a listed consumer's `_TIMEOUT_MS` reaches its own call the same way (the
  planned `HttpCall`'s `timeout_ms`, the value `calls::Call` posts with); a consumer name `Audit`,
  `-a`, `a_b`, an empty one, `a,a` and a name of 64 characters are refused, one of 63 characters
  is taken; `my-part` maps to `CLOUDSPEC_ESS_EVENTS_MY_PART_*`; a
  `CLOUDSPEC_ESS_EVENTS_OTHER_URL` whose consumer is not listed is named in the stderr line; the
  call names are `cloudspec-events` and `cloudspec-events-<name>`.
- `run --help` lists `CLOUDSPEC_ESS_STATE_DIR` and the variables of both forms
  (`cloudspec_environment.rs` gains one assertion on the help's table).
- Docs (D6): the status row "Run configured by a generated Kubernetes deployment"
  (`crates/spindle-docs/src/status.rs:503-508`) names `the_single_form_posts_the_named_events`
  beside its present test; `website/docs/concepts/deployment-targets.md` lists the new variables
  and the call names `cloudspec-events` and `cloudspec-events-<name>`; the generated pages
  `website/docs/reference/cli.md`, `website/docs/status.md` and `website/data/status.json` are
  regenerated on the unit's branch (`task docs-generate`); `task docs-check` passes on the branch.
- Docs (D6): the `[egress]` section of `website/docs/concepts/environment-and-admission.md` (at
  `:167`) says a consumer named by the `CLOUDSPEC_ESS_EVENTS*` variables posts as an `[egress]`
  entry of the environment document does, and names the call `cloudspec-events` or
  `cloudspec-events-<name>`.
- Test environment (D7): `scripts/gate-scripts.adversary-test.sh` gains a case, red on a stub copy
  of `Taskfile.yml` that drops any of the five names from the test step, PostgreSQL or macOS
  nextest line and green on this tree; under 1 s.

## Scope

Derived 2026-11-30 at 49631a56b (`wave/49` closed) and cloudspec 491d177fb. Every line is
**cited** (read from the tree) or **inferred**.

- Primary surface: `crates/spindle-cli`, the variables a served `run` reads and its egress plan
  — cited
- `crates/spindle-cli/src/cloudspec.rs`: `ACTED_ON` `:27-33`, `Variables` `:37-46`, `of` `:54-70`,
  `unacted` `:99-122`, the unit tests `:123-172`; the consumers, the state directory and their
  refusals added here — cited
- `crates/spindle-cli/src/egress.rs`: `plan` `:102-200` takes the consumers beside the
  environment (D3); the module comment `:1-33` — cited
- `crates/spindle-cli/src/main.rs`: the token's conflict check `:100-133` (the new variables'
  conflicts beside it), the `cloudspec.unacted` call `:852`, the egress plan `:1006-1015`, the
  state passed to `serve::serve` `:1062-1067` — cited
- `crates/spindle-cli/src/cli.rs`: `KUBERNETES_ENVIRONMENT` `:25-34` (the help's table), the
  `[egress]` paragraph of `run`'s help `:270-283` — cited
- `crates/spindle-cli/src/serve.rs`: the state directory match `:362-389` reads the variable where
  `--state` is absent and `sqlite` is bound — cited
- `crates/spindle-capability/src/environment.rs`: `egress_of` `:347-370`; the resolution of an event
  to its publishing component made callable for one name and for `*` — inferred (one helper, no
  change to the document's shape or its checks)
- `Taskfile.yml:87`, `:211`, `:229` (`env -u` of the five fixed names) and
  `scripts/gate-scripts.adversary-test.sh:275` (the pinned macOS line) — cited
- Docs: `website/docs/concepts/deployment-targets.md:49-64` (the variable table) — cited;
  `website/docs/concepts/environment-and-admission.md:167` (the `[egress]` section) — cited; the
  status row "Run configured by a generated Kubernetes deployment",
  `crates/spindle-docs/src/status.rs:503-508`, names the new test — cited; `CHANGELOG.md` — inferred
- Tests: `crates/spindle-cli/tests/spindle-cli/cloudspec_events.rs` (new) and its `mod` line in
  `crates/spindle-cli/tests/spindle-cli/main.rs`; `egress.rs` test helpers made `pub(super)` where
  they are not yet (`crates/spindle-cli/tests/spindle-cli/egress.rs:36-366`); one help assertion
  in `crates/spindle-cli/tests/spindle-cli/cloudspec_environment.rs` — inferred
- Not touched: the egress lanes and posting (`egress.rs:200-557`), `calls.rs` (a refusal is
  wrapped with the variable's name, not reworded), `spindle-kernel` — cited
- Generated pages, regenerated with `task docs-generate` on this unit's branch:
  `website/docs/reference/cli.md` (from `run --help`, `crates/spindle-docs/src/main.rs:6-8`),
  `website/docs/status.md` and `website/data/status.json` (from `status.rs`,
  `crates/spindle-docs/src/main.rs:9`) — cited
- Shared with U2 of this wave: `CHANGELOG.md` (one entry each, different subsections),
  `crates/spindle-docs/src/status.rs` (different rows: `:503-508` here), and the generated
  `website/docs/status.md` and `website/data/status.json`, which both units regenerate — cited.
  Order: U1 merges first, U2 after it (U2 depends on U1 for merge order only); each unit
  regenerates the pages on its own branch, and the coordinator regenerates them on `wave/50` after
  U2's merge and runs `task docs-check` there.

## Delivered

Wave 50, unit U1, merged into wave/50 at e882acf0b (unit acb517f21, adversary merge 3a33e2c12 of 807eceb3c, round 2 96025c984). The adversary's red cases: an empty `CLOUDSPEC_ESS_STATE_DIR` was taken as the directory "" and the run wrote its lock and SQLite files into the working directory, where `--state ""` is refused; `*` beside a name no component publishes was read as `*` alone and the run served. Both now exit as the story's rules say: the empty directory exits 2 naming the variable, and every name beside `*` is checked (an unpublished one exits 3). The deployment generator writes the list form at cloudspec 27da731ab.

Changed from the plan, during the wave:

- The fixture's `ledger` component also publishes `tasks.ledger.ClosureRecorded`, so `*` posts three events; the `*` cases check `board`'s two in commit order and `ledger`'s one on its own lane.
- The restart case sets `CLOUDSPEC_ESS_EVENTS=TaskOpened,TaskClosed`, so the event after the restart can be posted.
- An ignored `CLOUDSPEC_ESS_STATE_DIR` (memory or postgres binding) is named in its own warn line; the line naming variables not acted on is written before the bindings are known.
- The unit tests in `cloudspec.rs` were written with the parser and have no red run.
