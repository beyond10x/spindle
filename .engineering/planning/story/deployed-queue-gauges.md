---
format: aep.planning-md/3
id: story:deployed-queue-gauges
kind: story
status: implemented
title: The control process of deploy writes its instances' queue gauges
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:queue-families
- depends_on: story:control-process-metrics
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Cargo.lock
- confidence: cited
  path: README.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/run_component.rs
- confidence: cited
  path: crates/spindle-control/src/bin/spindle-control-fixture.rs
- confidence: cited
  path: crates/spindle-control/src/collect.rs
- confidence: cited
  path: crates/spindle-control/src/control.rs
- confidence: cited
  path: crates/spindle-control/src/hub.rs
- confidence: cited
  path: crates/spindle-control/src/lib.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/adversary_w43_u1.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/control.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/host/component.rs
- confidence: cited
  path: crates/spindle-host/src/host/queues.rs
- confidence: cited
  path: crates/spindle-host/src/lib.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w58_u1.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/telemetry.rs
- confidence: cited
  path: crates/spindle-ingress/Cargo.toml
- confidence: cited
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/observe/metrics.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w58_u1.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: crates/spindle-kpi-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-kpi-api/source.schema.json
- confidence: cited
  path: crates/spindle-kpi-api/types-report.json
- confidence: cited
  path: crates/spindle-kpi-api/types.rs
- confidence: cited
  path: crates/spindle-observe-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-observe-api/source.schema.json
- confidence: cited
  path: crates/spindle-observe-api/types-report.json
- confidence: cited
  path: crates/spindle-observe-api/types.rs
- confidence: cited
  path: crates/spindle-target/src/process.rs
- confidence: cited
  path: crates/spindle-target/tests/spindle-target/telemetry.rs
- confidence: cited
  path: crates/spindle-telemetry/src/endpoint.rs
- confidence: cited
  path: crates/spindle-telemetry/src/frame.rs
- confidence: cited
  path: crates/spindle-telemetry/src/lib.rs
- confidence: cited
  path: crates/spindle-telemetry/src/sender.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/adversary_w58_u1.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/main.rs
- confidence: cited
  path: crates/spindle-telemetry/tests/spindle-telemetry/transport.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/generated
- confidence: cited
  path: ess/generated/jsonschema/.ess-output/state.json
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: ui/src/api/generated/.ess-output/state.json
- confidence: cited
  path: ui/src/api/generated/source.schema.json
- confidence: cited
  path: ui/src/api/generated/types-report.json
- confidence: cited
  path: ui/src/api/generated/types.ts
- confidence: cited
  path: ui/src/api/shapes.ts
- confidence: cited
  path: website/docs/concepts/observe.md
- confidence: cited
  path: website/docs/reference/cli.md
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T17:30:24Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "proposed", to: "active", at: "2026-12-01T17:30:24Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "active", to: "implemented", at: "2026-12-01T19:33:17Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":6}}}
---
# The control process of deploy writes its instances' queue gauges

## Outcome

`GET /__spindle/metrics` on the control process of `deploy` writes the four queue gauges of
`story:queue-families` for each running instance, with the labels a served run gives them and
`placement` last, as `story:control-process-metrics` labels the other families:

- `spindle_outbox_envelopes` and `spindle_outbox_oldest_age_seconds`, labelled `component`;
- `spindle_binding_unacknowledged_envelopes`, per `at_least_once` binding the instance's component
  publishes, labelled `component`, `domain`, `kind="binding"`, `name`;
- `spindle_timer_pending_ticks`, per periodic binding whose command the component accepts, with the
  same four labels.

`GET /__spindle/metrics/families` on the control process lists the four, `placement` last. A
telemetry frame carries what waits only to a collector that says it reads it (D1), so a control
process of an older release reads the same frames as before, and a newer control process reads an
older instance's frames and writes no gauge for it. `GET /api/stream` is unchanged (D6).

Relations:

- `decomposes epic:runtime-observability-depth`, order 11 in its table
  (`.engineering/planning/epic/runtime-observability-depth.md:104`). That row lists "a telemetry
  frame that carries a gauge" as a prerequisite. This story delivers it (D1, D2): no other story
  has to change the frame first.
- `depends_on story:queue-families` and `story:control-process-metrics`, as drafted. Both are
  implemented.
- New, for the coordinator to record: `story:telemetry-frame-capacity` `depends_on` this story
  (D5 A): it reuses this story's read variable and sizing row when it changes the frame.

Every line reference is read at 51048d146 (wave 57 integrated and closed).

## Why

The epic promises the queue families "on run, deploy and every component process"
(`runtime-observability-depth.md:7`, `:27-29`). `story:queue-families` D7 kept them to a served
`run --observe` (`.engineering/planning/story/queue-families.md:149-152`): the control process
writes only what a frame carries, and a frame carries catalogue counters and histograms
(`crates/spindle-telemetry/src/frame.rs:102-124`). What waits builds up across processes
(`queue-families.md:108-111`), so a deployed run is where these gauges matter. Filed by the
coordinator on 2026-11-29 from wave 45's plan critics (scope, round 1).

### Why a new field cannot simply be sent

- `Frame` is `deny_unknown_fields` (`frame.rs:104`). `FrameReader::next_frame` turns a line that
  does not parse into `InvalidData` (`:213-215`), and the collector's read loop ends on it
  (`crates/spindle-control/src/collect.rs:181`). A frame with a field an older control process does
  not know closes the connection, and every later frame of that instance, counters included, is
  lost the same way.
- The generated `spindle.observe.Sample` schema has `additionalProperties: false`
  (`ess/generated/jsonschema/schema/types/spindle.observe.Sample.schema.json`), and so does the
  UI's `conform` (`ui/src/lib/conform.ts:55-57`).
- Today `deploy` launches its own binary for every instance (`crates/spindle-cli/src/deploy.rs:56-74`),
  so control process and instance are one release. Mixed releases come from another caller of
  `spindle-control` or of a launcher. D1 holds either way.

### What exists

- The host builds a `Queues` snapshot only while a `Reader` holds it
  (`crates/spindle-host/src/host.rs:1914-1923`); `Host::reader` hands one out and publishes a
  current snapshot (`:1874-1905`). `queues` labels it from the IR
  (`crates/spindle-host/src/host/queues.rs:73-144`).
- The served run writes the gauges in `queued`, at the reader's clock
  (`crates/spindle-ingress/src/observe/metrics.rs:918-980`): the age as `clock.wall()` less the
  oldest staging instant, a tick pending where `pending_from <= clock.now()`, a series from the
  first scrape that finds it non-zero, then on every scrape.
- The control process writes `FRAMED`, 17 families (`metrics.rs:438-459`), through
  `deployment_exposition` (`:468-488`), from each instance's last frame (`hub.rs:151-165`).
- A component process starts its sender in `link`
  (`crates/spindle-cli/src/component.rs:689-694`); the control's test instance starts its own
  (`crates/spindle-control/src/bin/spindle-control-fixture.rs:62-75`).
- Every launcher's variables come from `launch_variables`
  (`crates/spindle-target/src/process.rs:398-446`, `SPINDLE_TELEMETRY` at `:440-446`), which the
  process launcher (`:280`) and QEMU's guest init (`crates/spindle-qemu/src/lib.rs:383-391`) call.
  Firecracker builds its own (`crates/spindle-firecracker/src/lib.rs:734`).
- The frame's size budget: `FRAME_LIMIT` is 1,048,576 bytes; its derivation sums to 1,030,976
  (`frame.rs:51-76`: 1,024 fixed, 16 answers of 8,192, 720 histograms of 704, 3,500 counters of
  112), so 17,600 bytes are spare.

## Decisions

- D1 (default A): how a frame carries the gauges so that an older control process still reads it.
  - A (default): an optional field, sent only to a collector that reads it.
    - `spindle.observe.Sample` and `Frame` gain `queues`, optional
      (`#[serde(default, skip_serializing_if = "Option::is_none")]`, as `RecentAnswer::payload`,
      `frame.rs:139-140`). `Frame` stays `deny_unknown_fields`; `PROTOCOL` stays
      `spindle-telemetry/1`.
    - A new variable `SPINDLE_TELEMETRY_READS`, beside `SPINDLE_TELEMETRY`
      (`crates/spindle-telemetry/src/endpoint.rs:16-18`): a comma-separated list of optional
      fields the collector reads. `launch_variables` sets `SPINDLE_TELEMETRY_READS=queues`
      wherever it sets `SPINDLE_TELEMETRY`, because a launcher and `FrameReader` ship in one build.
    - `SenderOptions::from_lookup` (`sender.rs:76-99`) reads it; a word the instance does not know
      is ignored. `Transmitter::frame` (`:145-170`) fills `queues` only where the list names
      `queues` and the instance gave a source (`SenderOptions::with_queues`). `Sender::from_env`
      gives none, so the QEMU probe, the Firecracker guest init and the target fixture send what
      they send today.
    - The component process gives a source, over `host.reader()`, only where the list names
      `queues`. Otherwise no reader holds the snapshot and the host builds none, as today.
    - Wire format: this is an additive change to `spindle-telemetry/1`, made only toward a
      collector that names `queues`. An older control process never names it and reads the same
      frame as before; a newer one reads an older instance's frame with `queues` absent. It is
      backward compatible, so it is not the operator's.
  - B: the gauges as extra `counters` entries under reserved names. No shape change: an older
    control process skips a name its catalogue lacks (`metrics.rs:1091-1096`). Not taken:
    `Sample.counters` is cumulative (`ess/domains/observe.yaml:181-182`, `:214`), the UI holds
    every sample counter to a catalogued counter that never falls
    (`ui/src/api/types.test.ts:83`, `:94-97`), and rates read a falling gauge as a reset.
  - C: the field always sent. Not taken: an older control process closes the connection on the
    first such frame (Why). This is the only option that breaks an older release; it would be the
    operator's.
- D2 (default A): what the field holds.
  - A (default): a typed reading of one instance, taken at the frame's instant.
    `spindle.observe.QueueReading`: `outbox`, optional, `{envelopes, oldest_age_us}`;
    `unacknowledged` and `pending_ticks`, each a list of `spindle.observe.BindingGauge`
    `{binding, value}`. The control process adds `component` (the instance's), `domain` (the
    invoked command's, from its IR, as `queues.rs:87-96` derives it) and `kind="binding"`, and
    writes a binding only where its model lets that component report it: an `at_least_once`
    binding whose event the component publishes, or a periodic binding whose command it accepts.
    Every other binding name in a frame is not written.
    - One public function derives what each component may report:
      `spindle_ingress::reportable_queues(ir: &EssIr) -> ReportableQueues`, per component its
      reportable `at_least_once` bindings and periodic bindings, each with its domain.
      `Control::start` calls it once and the hub keeps the result; `deployment_exposition` takes
      it beside the instances, so the control process and the ingress cases write through the
      same derivation.
  - B: generic gauges, `{family, labels, value}`. Not taken: label values would come from the
    wire, not from the control process's model (epic `:30-32`).
  - C: gauges as catalogue entries of a new kind. Not taken: it changes
    `spindle.observe.CounterKind` (`observe.yaml:145-147`), `Counters`' slots
    (`crates/spindle-telemetry/src/counters.rs:127-150`) and `GET /api/catalogue`.
- D3 (default A): when a series is written.
  - A (default): the instance lists an entry from the first frame that finds it non-zero, then in
    every frame, at 0 too, the rule of `story:queue-families` D5, kept by the reading's source
    instead of the recorder. The control process writes every listed entry. The families'
    summaries (`metrics.rs:206-250`) then hold for both writers, and a binding that never held
    anything stays out of the frame.
  - B: every gauge from the first frame, at 0 too. Not taken: the summaries would be wrong for
    the control process.
  - C: the control process remembers what it has seen, per instance. Not taken: new state in the
    hub, and every idle binding in every frame.
- D4 (default A): the clock a reading is taken on.
  - A (default): the instance's, at the frame's instant: the age is `clock.wall()` less the oldest
    staging instant, in whole microseconds, and a tick is pending where `pending_from` is at or
    before `clock.now()`, as `queued` reads them at a scrape (`metrics.rs:925-969`). The control
    process writes the age as `queued` does, `Value::Seconds`. It is up to one sample period old.
  - B: carry the staging instant and age it at the scrape. Not taken: the control process's clock
    and a guest's need not agree, and a kept last frame would age without end.
- D5 (default A): what is shared with `story:telemetry-frame-capacity`.
  - A (default): the mechanism, not the story. That story stays a draft with its own open design
    (`.engineering/planning/story/telemetry-frame-capacity.md:47-55`). It reuses
    `SPINDLE_TELEMETRY_READS` for any field it adds, such as one that splits a frame. This story
    adds one row to `FRAME_LIMIT`'s derivation: the reading's fixed part, 256 bytes, and one
    112-byte entry per binding and timer, 110 in the example catalogue, 12,576 bytes in all,
    within the 17,600 spare. `FRAME_LIMIT` does not change.
  - B: one story for both. Not taken: that story's design is open, and it would hold this one.
  - C: nothing shared. Not taken: two ways of saying what a collector reads, on one wire.
- D6 (default A): `GET /api/stream`.
  - A (default): unchanged. The hub keeps the frame with its reading as the instance's last
    (`hub.rs:142-148`) and publishes the sample without `queues` (`:136-141`). A reader of the
    stream that validates against an older `Sample` schema reads every sample as before. The
    `queues` field's summary says the stream leaves it out.
  - B: stream it. Not taken: no acceptance line asks the UI to show what waits, and an outside
    reader with the older schema (`additionalProperties: false`) would refuse such a sample.
- D7 (default A): what an instance that no longer runs writes.
  - A (default): gauges only for an instance in state `running`; its counters stay at its last
    frame (`story:control-process-metrics` D5). What waited in a process that ended no longer
    waits there.
  - B: its last gauges, as its counters. Not taken: an exited instance would show envelopes
    waiting forever.
- D8 (default A): how the deploy case gets a non-zero gauge.
  - A (default): the control's test instance takes a setting `queue_reading`, a JSON reading it
    sends in place of its host's. Its host's own reading is sent otherwise. The case is then
    deterministic, and the instance's own reading is checked in the CLI and host cases.
  - B: a real queue. Not taken: `notes`' one binding is `at_most_once`
    (`crates/spindle-control/tests/fixtures/notes/system.yaml:41`), and an unacknowledged envelope
    needs a peer that breaks the link protocol inside a deployment.

## Acceptance

Each case fails before the change, or is named a guard. No case makes a network request off
loopback or a model call. Each case ends within 60 s, and the `spindle-telemetry`,
`spindle-target`, `spindle-host`, `spindle-ingress`, `spindle-control` and `spindle-cli` test
steps stay within 120 s. New cases go into each crate's one test binary, in existing modules. A
case that names a type or function the change adds fails before it by not compiling.

### Telemetry, `crates/spindle-telemetry/tests/spindle-telemetry/transport.rs`

- `a_frame_carries_queues_when_its_collector_reads_them` (D1).
  - Setup: `SenderOptions::from_lookup` with `SPINDLE_TELEMETRY`, `SPINDLE_INSTANCE_ID` and
    `SPINDLE_TELEMETRY_READS=queues`, `with_queues` a source of one fixed reading.
  - After: `Transmitter::frame().queues` is that reading.
  - Cost: in process, no socket.
- `a_frame_for_a_collector_that_reads_no_queues_has_the_older_fields` (D1 guard).
  - Setup: as above with `SPINDLE_TELEMETRY_READS` unset, then with it `parts`, a word the
    sender does not know; the same source given.
  - After: each frame's JSON has exactly the nine keys of before: `instance_id`, `sequence`, `at`,
    `period_ms`, `counters`, `histograms`, `recent`, `resources`, `dropped_frames`.
  - Cost: in process.
- `a_frame_of_an_older_instance_is_read_without_queues` (D1 guard).
  - Setup: `ess/fixtures/observe/samples/rally-table-0/00.json`, a sample recorded before the
    change, parsed as `Frame`.
  - After: it parses, `queues` is `None`.
  - Cost: one file read.
- `a_frame_with_queues_validates_against_the_sample_schema`.
  - Setup: as `a_frame_validates_against_the_sample_schema` (`transport.rs:191-243`), the frame
    with a reading of one outbox, one unacknowledged and one pending entry.
  - After: it validates. Before, the schema refuses `queues`.
  - Cost: in process, one socket in the case's directory, as the case it follows.
- `the_frame_limit_holds_the_largest_frame_it_was_sized_for` (`frame.rs:448-449`), guard: the
  built frame gains a reading of 110 entries with 64-byte names, and stays within `FRAME_LIMIT`.

### Target, `crates/spindle-target/tests/spindle-target/telemetry.rs`

- `the_launcher_says_what_its_collector_reads` (D1).
  - After: `launch_variables(&plan, Some(&endpoint))` holds `SPINDLE_TELEMETRY_READS=queues`;
    `launch_variables(&plan, None)` holds neither telemetry variable.
  - Cost: in process.

### Host, `crates/spindle-host/tests/spindle-host/telemetry.rs`

- `a_queue_reading_lists_an_entry_from_its_first_value` (D3, D4).
  - Setup: hand-built `Queues` (its fields are public, `queues.rs:22-71`) on a `ManualClock`: an
    outbox of 3 staged at the clock's instant, one `at_least_once` binding at 0, one periodic
    binding pending from the clock's instant. The clock moves 7 s.
  - After: the reading's `outbox` is `{3, 7000000}`, `pending_ticks` holds the binding at 1, and
    `unacknowledged` is empty. From a second snapshot with every value 0, the same source lists
    the outbox and the tick at 0 and still no unacknowledged entry.
  - Cost: in process, no host.

### Ingress, `crates/spindle-ingress/src/observe/metrics.rs` tests (`mod queues`, `:1840`)

The fixtures are those the module already loads: `notice` (`notice()`, `:1870`;
`crates/spindle-host/tests/fixtures/adversary/notice/components.yaml:27`, `pin-post`
`at_least_once` from `notice-source` to `notice.sink.Pin`) and rally (`:1974`; its periodic
binding `tick`, `examples/rally/ess/components.yaml:49-51`, accepted by `rally-table`; its event
bindings `at_most_once`, `:72-122`).

- `reportable_queues_names_what_each_component_may_report` (D2).
  - After: on `notice`, `notice-source` reports `pin-post` as unacknowledged with domain
    `notice.sink`, and `notice-sink` reports nothing. On rally, `rally-table` reports `tick` as a
    pending tick with domain `rally.table`, no component reports an unacknowledged binding (each
    is `at_most_once`), and neither player reports anything.
  - Before: the function does not exist.
  - Cost: in process, two compiled specifications the module already compiles.
- `a_frame_reading_is_written_as_a_served_run_writes_its_queues` (D2, D4).
  - Setup: on `notice`, a `Queues` snapshot of `notice-source` with 2 envelopes staged 3 s ago
    and 3 unacknowledged for `pin-post`, written by `queued`; and `deployment_exposition` of one
    instance `notice-source-0`, its frame carrying the reading of the same snapshot and
    `no-such-binding` at 1, given `reportable_queues(&notice())`. The same on rally for
    `rally-table` with `tick` pending, as instance `rally-table-0`.
  - After: the deployment text holds
    `spindle_binding_unacknowledged_envelopes{component="notice-source",domain="notice.sink",kind="binding",name="pin-post",placement="notice-source-0"} 3`
    and
    `spindle_timer_pending_ticks{component="rally-table",domain="rally.table",kind="binding",name="tick",placement="rally-table-0"} 1`.
    Each of the four families' sample lines is `queued`'s line with `,placement="<instance>"`
    appended, and no line names `no-such-binding`.
  - Under an empty `ReportableQueues` the two lines above are missing, so the case fails.
  - Cost: in process.
- `the_deployment_families_are_those_a_frame_feeds` (`metrics.rs:1803-1836`), changed: `FRAMED`
  holds 21 families, the four gauges among them, each `placement` last.

### Control, `crates/spindle-control/tests/spindle-control/control.rs`

Each deploys `notes` once, as the cases beside them do (`placement`, `:41-65`); the control process
binds every instance's listeners itself and hands them over at launch.

- `the_control_process_writes_its_instances_queue_gauges` (D2, D8).
  - Setup: `pad-0` with `queue_reading` = an outbox of 2 envelopes aged 3,000,000 µs and
    `unacknowledged` naming `shelve-note` (`at_most_once`) and `no-such-binding`, each 1.
  - After: `/__spindle/metrics` holds `spindle_outbox_envelopes{component="pad",placement="pad-0"} 2`
    and `spindle_outbox_oldest_age_seconds{component="pad",placement="pad-0"} 3`, and no
    `spindle_binding_unacknowledged_envelopes{` line. No gauge line names `shelf-0`, whose own
    reading never held anything.
  - Before: no line of either family.
  - Cost: 1 deployment, 2 instances, scrapes until the first frame lands.
- `an_exited_instance_writes_no_queue_gauges` (D7).
  - Setup: `pad-0` with `queue_reading` as above and `exit_after_ms` 1500.
  - After: once `pad-0` is `exited` (`state_of`, `:701`), `/__spindle/metrics` holds its
    `spindle_commands_total` series and no `spindle_outbox_` line.
  - Under D7 B this case fails. Before the change it passes: a guard of D7.
  - Cost: 1 deployment, one wait for an exit.
- `the_control_process_has_a_series_per_instance` (`:1002-1036`), changed: `FRAMED_FAMILIES`
  (`:905-923`) holds 21 families. It fails before: the `# TYPE` lines name 17.
- `the_control_families_match_its_exposition` (`:1150`), guard, unchanged.
- `the_stream_carries_one_sample_per_instance_per_period` (`:545`), guard, with one more
  assertion: no streamed sample has a `queues` key (D6). Under D6 B it fails.

### CLI, `crates/spindle-cli/tests/spindle-cli/run_component.rs`

- `a_component_process_sends_its_queues_to_its_collector` (D1).
  - Setup: `shelf` of `notes` launched by `ProcessLauncher::with_telemetry` on a socket the case
    binds, its link listener handed over (`bound`, `:204`), as
    `a_second_specification_runs_split` launches it (`:658-752`). No `pad` runs: the sender starts
    before the link wait (`component.rs:689-694`).
  - After: the first frame of `shelf-0` carries `queues`.
  - Cost: 1 process, 1 frame. It hands its listeners over, so it is not added to `CASES`.

### Other checks

- `task generate:observe` leaves no diff; `check:the_observe_domain_validates`,
  `check:the_generated_types_have_no_drift` and
  `check:every_fixture_answer_validates_against_its_schema` pass on the regenerated files.
- `check:ui`: `ui/src/api/types.test.ts`, every recorded sample still conforms (guard), and
  `vue-tsc` accepts `sampleShape` with `queues`.
- `task docs-check` passes with `website/docs/reference/cli.md` regenerated.
  `cargo clippy --workspace --all-targets -- -D warnings` passes.
- The report names each new case's measured time, and any case over 5 s by name.

## Scope

Every line reference is read at 51048d146. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong).

### Files the change lands on

Code:

- `crates/spindle-telemetry/src/frame.rs`: `Frame` (`:102-124`) gains `queues`; new
  `QueueReading`, `OutboxReading`, `BindingGauge`; the sizing table, `mod sizing` and the
  compile-time asserts (`:22-76`) gain the reading's row; the size test (`:448-449`). Cited.
- `crates/spindle-telemetry/src/endpoint.rs`: `ENV_TELEMETRY_READS` beside `:16-18`. Cited.
- `crates/spindle-telemetry/src/sender.rs`: `SenderOptions` (`:21-32`), `from_env`'s UTF-8
  check (`:66-73`), `from_lookup` (`:76-99`), `with_queues`, `Transmitter::frame` (`:145-170`).
  Cited.
- `crates/spindle-telemetry/src/lib.rs`: re-exports and the transport docs. Inferred.
- `crates/spindle-target/src/process.rs`: `launch_variables` (`:398-446`). Cited.
- `crates/spindle-host/src/host/queues.rs`: a reading source over a `Reader` beside `queues`
  (`:73-144`), keeping what it has listed; re-exported at `host.rs:37` and `lib.rs:36`. Inferred
  placement.
- `crates/spindle-cli/src/component.rs`: `link` (`:689-694`) builds the options from the
  environment and, where they read `queues`, gives the source over `host.reader()`. Cited.
- `crates/spindle-cli/src/cli.rs`: the `--component` help (`:350-351`) and `play`'s (`:905-906`)
  name what the frames carry where the launcher asks. Cited.
- `crates/spindle-control/src/bin/spindle-control-fixture.rs`: its sender (`:62-75`) reads the
  environment, sends its host's reading or the setting `queue_reading` (D8); module doc
  (`:1-16`). Cited.
- `crates/spindle-control/src/control.rs`: `Control::start` calls
  `spindle_ingress::reportable_queues(&ir)` beside the catalogues (`:393-399`) and hands the
  result to `Hub::new` (`:415`). Cited.
- `crates/spindle-control/src/hub.rs`: `Hub` (`:32-39`), `new` (`:42-68`), `frame` (`:136-149`,
  D6), `metrics` (`:151-165`, running instances' readings, D7). Cited.
- `crates/spindle-control/src/lib.rs`: the route table's metrics rows (`:49-50`). Cited.
- `crates/spindle-ingress/src/observe/metrics.rs`: `FRAMED` (`:438-459`) gains the four gauges;
  new `reportable_queues` and `ReportableQueues` beside `deployment_exposition`;
  `deployment_exposition` (`:468-488`) takes the `ReportableQueues` and writes each reading,
  sharing `queued`'s lines (`:918-980`); its other caller, the unit test at `:1824`, passes an
  empty set; module doc (`:41-43`). Cited. Whether `queued` and the reading share one writer
  is the implementor's. Inferred.
- `crates/spindle-ingress/src/lib.rs:103`: re-exports `reportable_queues` and
  `ReportableQueues` beside `deployment_exposition`. Cited.
- Every `Frame` literal gains `queues: None`: `metrics.rs:1729`, `frame.rs:404`, `:461`,
  `crates/spindle-control/src/collect.rs:326`, `hub.rs:312`,
  `crates/spindle-control/tests/spindle-control/adversary_w43_u1.rs:92`, `:306`. Cited.

Specification and generated types:

- `ess/domains/observe.yaml`: `spindle.observe.Sample` (`:177-209`) gains `queues`, optional,
  its summary saying the stream leaves it out; `QueueReading`, `OutboxReading` and `BindingGauge`
  follow `CounterValue` (`:211-221`). The specification rule on technical words is about a
  product's specification; this domain already names the `queue` level (`:569-571`). Cited.
- Regenerated by `task generate:observe`: `ess/generated/jsonschema`,
  `crates/spindle-observe-api`, `ui/src/api/generated`. Cited.
- `ui/src/api/shapes.ts`: `sampleShape` (`:120`) gains `queues`, optional, as `Shape<T>` requires
  (`ui/src/lib/conform.ts:23-26`). Cited.

Tests:

- `crates/spindle-telemetry/tests/spindle-telemetry/transport.rs`. Cited.
- `crates/spindle-target/tests/spindle-target/telemetry.rs`. Cited.
- `crates/spindle-host/tests/spindle-host/telemetry.rs`. Cited.
- `crates/spindle-ingress/src/observe/metrics.rs` tests. Cited.
- `crates/spindle-control/tests/spindle-control/control.rs`. Cited.
- `crates/spindle-cli/tests/spindle-cli/run_component.rs`. Cited.

Documents:

- `AGENTS.md`: the rows of `crates/spindle-target/` (`:28`, the variable), `crates/spindle-telemetry/`
  (`:31`, the field and the variable), `crates/spindle-host/` (`:32`, the reading) and
  `crates/spindle-control/` (`:39`, the gauges, running instances only). Cited.
- `docs/design/observe.md`: the frame (`:81-84`), the control process's Prometheus text
  (`:267-272`), and the queue bullet, whose "A deployed run writes none of them … the frame does
  not change" (`:447-449`) goes. Cited.
- `website/docs/concepts/observe.md`: "A deployed run does not write them yet" (`:145-147`), the
  telemetry section (`:258-271`, the variable and the field) and the control process's metrics
  row (`:325`). Cited.
- `README.md`: the `crates/spindle-telemetry` row (`:297`). Inferred.
- `CHANGELOG.md`: one entry under `## [Unreleased]` (`:7`), `### Added` (`:9`). Cited.
- `website/docs/reference/cli.md`: regenerated by `task docs-generate`. Cited.

### Details

- No new test file, no new fixture directory, no `Cargo.toml` change: `spindle-control` already
  depends on `spindle-ingress` and `spindle-telemetry`, `spindle-host` on `spindle-telemetry`.
  Inferred for `spindle-host`'s use of the new types.
- No fixture under `ess/fixtures/observe/` changes: every recorded sample has no `queues`.
  Cited.
- Not touched: `crates/spindle-control/src/collect.rs` apart from its test literal,
  `crates/spindle-control/src/server.rs`, the UI's screens, `crates/spindle-firecracker` (its
  guests get no variable and send what they send today), `.engineering/planning/`. Cited.

### Would collide with

- `story:telemetry-frame-capacity` (draft): `frame.rs` (`:22-76`, the size test), `sender.rs`
  (`Transmitter::frame`), `lib.rs`, `transport.rs`, and `Sample` if it splits a frame. Not in one
  wave with this story; under D5 A it follows it. Cited.
- `story:trace-nouns-specified` (draft): `ess/domains/observe.yaml` and the generated types. Not
  in one wave. Cited.
- `story:otlp-trace-export` (draft): `metrics.rs`. Different functions; low. Inferred.
- `story:control-runs-its-own-specification`, `story:control-launches-microvms`,
  `story:telemetry-binding-per-vm-instance` (drafts): `control.rs`. This story edits
  `Control::start`'s catalogue lines only; low. A microVM launch through `launch_variables`
  would carry the variable too. Cited.

### Not in this story

- A page or panel that shows what waits; `GET /api/stream` keeps its samples as they are (D6).
- The families a frame still does not feed (`story:control-process-metrics` D12).
- Frames over `FRAME_LIMIT` (`story:telemetry-frame-capacity`).
- Firecracker guests sending a reading.

### Confidence

- High: an older control process reads every frame this change sends it (D1 A): the variable is
  only set by a launcher of this release.
- Medium: the sizing row (D5), inferred from `frame.rs:51-76` and the counter row's 48 bytes of
  keys, which the size test checks; the times of the two deploying cases, measured near those of
  the 12 deploying cases of `control.rs` in earlier gate runs, not for this story.
- Low: none.

## Delivered

Wave 58, unit U1, merged into wave/58 at d56e6fb02 (unit 4feefb786, adversary cases 360cc73e8 merged at 541e1ab03, round 2 a2910fe3f). The control process of `deploy` writes `spindle_outbox_envelopes`, `spindle_outbox_oldest_age_seconds`, `spindle_binding_unacknowledged_envelopes` and `spindle_timer_pending_ticks` at `GET /__spindle/metrics` for each running instance, labelled as a served run labels them with `placement` last, and lists them at `/__spindle/metrics/families`. A frame of `spindle-telemetry/1` gains the optional field `queues`, sent only where the launcher's variable `SPINDLE_TELEMETRY_READS` names `queues`; the process launcher and the QEMU guest's init set it. A binding is written only where `spindle_ingress::reportable_queues` lets the instance's component report it, an instance that no longer runs writes none, and `GET /api/stream` leaves the field out.

The adversary found two defects. F1: every deployed component process built a queue snapshot on each 1 ms deliver. Round 2 builds one only where what waits changed (`queues::unchanged`), and a call waiting on its peers publishes at each poll on a change. F2: a first reading with an envelope aged 0 wrote the age series, which a served run does not; round 2 makes `oldest_age_us` optional and writes the age series only where it is present. Round 2 also makes the reading ignore a key it does not know (F4), runs the CLI case on the restart fixture so a default reading fails it (F3), and fixes the design document and the concepts page (F5, F6).

Changed from the plan, during the wave:

- `oldest_age_us` is optional in the frame (round 2, F2).
- The reading and its inner gauges ignore unknown keys; the generated schema keeps `additionalProperties: false` (round 2, F4).
- spindle-ingress depends on the ess-domain crate for `reportable_queues`.
- The workspace test count rose from 2860 to 2903 in the unit.
