---
format: aep.planning-md/3
id: story:trace-nouns-specified
kind: story
status: implemented
title: Traces are in scope, and a trace and a span are specified in spindle.observe
relations:
- serves: vision:spindle
- decomposes: epic:runtime-observability-depth
- depends_on: story:observe-label-vocabulary
- informed_by: epic:runtime-observability
- depends_on: story:console-pages-specified
- depends_on: story:store-and-kernel-durations
- depends_on: story:view-read-families
- depends_on: story:binding-external-timer-durations
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/trace_nouns.rs
- confidence: cited
  path: crates/spindle-kpi-api
- confidence: cited
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-observe-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-observe-api/source.schema.json
- confidence: cited
  path: crates/spindle-observe-api/types-report.json
- confidence: cited
  path: crates/spindle-observe-api/types.rs
- confidence: cited
  path: docs/design/observe.md
- confidence: cited
  path: ess/domains/observe.yaml
- confidence: cited
  path: ess/fixtures/observe/requests/traced.json
- confidence: cited
  path: ess/fixtures/observe/traces
- confidence: cited
  path: ess/fixtures/observe/traces/rally-open-match.json
- confidence: cited
  path: ess/generated
- confidence: cited
  path: ess/generated/jsonschema
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: ui/src/api/adversary_w59_u1.test.ts
- confidence: cited
  path: ui/src/api/generated
- confidence: cited
  path: ui/src/api/shapes.ts
- confidence: cited
  path: ui/src/api/types.test.ts
- confidence: cited
  path: ui/src/api/types.ts
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T19:37:36Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-12-01T19:37:37Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-12-01T22:23:08Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
# Traces are in scope, and a trace and a span are specified in spindle.observe

## Outcome

`spindle.observe` declares the nouns a trace is made of before any story writes one (guardrail 7,
"domain first"):

- `spindle.observe.Trace`, a new root: the answer `GET /__spindle/traces/{trace_id}` will give
  (`story:request-span-tree` serves it), format `spindle-trace/1`, its `trace_id` and its spans
  as a flat list;
- `spindle.observe.Span`: its id, its parent's id, the level it times (`SpanLevel`, each word a
  `MetricLevel`), the label values of the vocabulary (`component`, `domain`, `kind`, `name`), the
  store access or the answer source where its level has one, its start and duration in
  microseconds, and its result;
- `TraceId` and `SpanId` in the W3C Trace Context form, `SpanLevel`, `SpanResult`, `StoreAccess`
  and `TraceFormat`;
- `RequestRecord.trace_id`, optional: absent from every record a run writes today.

The schema, the Rust types (`spindle-observe-api`) and the TypeScript types are regenerated. Two
fixtures, one rally `OpenMatch` trace and its request record, validate against them, and one test
module holds the rules a JSON Schema cannot (id form, one root, parents, nesting, labels the model
declares). The UI exports the trace types and checks the fixture against a `Trace` shape. The
design document records that traces are in scope. Nothing a run answers changes: no route, flag
or writer is added here.

Relations:

- `decomposes epic:runtime-observability-depth`, order 6
  (`.engineering/planning/epic/runtime-observability-depth.md:105`).
- `depends_on story:observe-label-vocabulary` and `story:console-pages-specified`, as drafted. Both
  are implemented.
- New, for the coordinator to record: `depends_on story:store-and-kernel-durations`,
  `story:view-read-families` and `story:binding-external-timer-durations`. D5, D6 and
  `trace_nouns::the_span_levels_are_metric_levels` read the duration families they added to
  `ess/fixtures/observe/metrics/families.json`. All three are implemented.
- Four stories rest on it: `story:request-span-tree`, `story:otlp-trace-export` and
  `story:trace-crosses-processes` (each `depends_on` it directly or through
  `story:request-span-tree`), and `story:console-span-waterfall`, which draws the trace fixture
  through the UI's `Trace` shape (`console-span-waterfall.md:24-32`).

Every line reference is read at aa7511ea4 (wave 58 integrated).

## Why

The epic promises "opt-in traces: one span tree per request, its trace id in the request log,
export over OTLP, and a trace that follows an event from one component process to another"
(`runtime-observability-depth.md:35-36`, acceptance `:63-64`). A trace and a span have no home in
any ESS document of this repository (`:89-91`; `ess/domains/observe.yaml` has neither), so this
story places them before the three stories that write, export and carry them.

### The exclusions this story lifts

Decided by the operator on 2026-12-01 (D58 A): the tracing stories of the epic are accepted in
order, this one first, then `story:request-span-tree`, `story:otlp-trace-export` and
`story:trace-crosses-processes` in later waves, each through plan critics. That lifts, for this
story and those three:

- the epic's "no tracing" exclusion and its hold on stories 6-8 and 10 (`:81`, `:115`, `:131-136`);
- `epic:runtime-observability`'s Out line "OTLP export, distributed tracing across components,
  per-envelope traces" (`.engineering/planning/epic/runtime-observability.md:59-60`);
- `docs/design/observe.md` § 9's "tracing individual envelopes end to end … is a later story"
  (`:312-314`).

### What the later stories need from the nouns

- `story:request-span-tree`: a root ingress span; a `command` span per command; `store` spans per
  read and per append and `external` spans under a command; a `binding` span per delivery under the
  command that emitted the event, holding the command it invoked; a `view` span; the `trace_id` in
  the record (`.engineering/planning/story/request-span-tree.md:42-50`, `:66`). Its spans are
  built from the records the histogram stories emit, so a span is one observation of a duration
  histogram at its level (`:52-55`).
- `story:otlp-trace-export`: span trees an OTLP/HTTP JSON exporter sends unchanged in shape, span
  attributes from the label vocabulary (`otlp-trace-export.md:31-35`). OTLP/JSON writes trace and
  span ids as 32 and 16 hexadecimal digits.
- `story:trace-crosses-processes`: a trace id and a parent span id an envelope carries, and a
  process that answers only the spans it holds, whose root's parent another process holds
  (`trace-crosses-processes.md:37-42`).

### What exists

- `RequestRecord` (`ess/domains/observe.yaml:406-507`), its answer `RequestLog` (`:544-567`),
  format `spindle-requests/1` (`:536-542`). The schema has `additionalProperties: false`
  (`ess/generated/jsonschema/schema/types/spindle.observe.RequestRecord.schema.json`) and the Rust
  type `deny_unknown_fields` (`crates/spindle-observe-api/types.rs:922-923`).
- The level of a family (`MetricLevel`, `observe.yaml:610-622`), the vocabulary (`MetricLabel`,
  `:633-658`; `MetricLabelKind`, `:660-668`), the answer source (`AnswerSource`, `:372-382`).
- Every level a request passes through has a `histogram` family in `seconds`: `ingress`,
  `command`, `store` (read and append, two families), `view`, `binding`, `external`; `timer` has
  the tick lag, outside any request (`ess/fixtures/observe/metrics/families.json`, read with `jq`).
- An envelope already carries a civil instant in microseconds since the Unix epoch, `sent_at_us`
  (`docs/design/observe.md:421-425`).
- Measured on a scratch copy of `ess/` with the pinned ESS 0.99.2 and a draft of these nouns:
  `ess specify validate --strict-requires` accepts it (0.08 s); generation writes 8 new schema
  files and changes every `spindle.observe.*` schema file's provenance digest, no file of another
  domain; `validate-bundle` enforces types, enums, required fields, `additionalProperties` and
  `>= 0` bounds, and does not enforce `value.utf8_bytes == 32`, `level != queue`, `spans.count >=
  1` or a `defined`/`missing` invariant (a fixture breaking each was accepted); the committed
  `RequestLog` schema refuses a record with `trace_id` (`'trace_id' was unexpected`), the new one
  accepts it and the five committed request logs.

## Decisions

- D1 (default A): where the trace lives.
  - A (default): one new root, `spindle.observe.Trace`, in `spindle.observe`, and `trace_id` on
    `RequestRecord`. The request log, the families and the label vocabulary a span refers to are
    there, and `OBSERVE_ROOTS` (`Taskfile.yml:7`) is the one list the projections read.
  - B: a domain `spindle.trace` of its own. Not taken: it would refer back to `spindle.observe`
    for every label and level, and its roots would join the same list.
  - C: the spans inside each `RequestRecord`. Not taken: the request log answer and the ring would
    grow by every span of every request, and a process of a split run holds spans of a request it
    has no record of.
- D2 (default A): the shape of a trace.
  - A (default): a flat list of spans, each naming its parent by id, ordered by `start_us`, then
    parent before child. OTLP's shape, and a process that holds part of a trace answers that part
    with no change of type.
  - B: a nested tree (`children: List<Span>`). Not taken: a part whose root's parent is in another
    process is no tree, and the exporter would flatten it again.
- D3 (default A): the id form. A design decision, not the operator's: no format another release
  reads changes (D9).
  - A (default): W3C Trace Context's. `TraceId`: 32 lowercase hexadecimal digits, not all 0;
    `SpanId`: 16, not all 0. Newtypes of `String` with `value.utf8_bytes == 32` and `== 16`; the
    digits and the not-all-0 rule are stated in the summaries and held by the test module (D10),
    since the schema keeps neither (measured). OTLP/JSON and a `traceparent` header write ids in
    this form, so `story:otlp-trace-export` and `story:trace-crosses-processes` pass them on
    unchanged. Trace flags and `tracestate` are not part of the nouns: whether a run traces is
    its flag, and what an envelope carries is `story:trace-crosses-processes`'s wire.
  - B: Spindle's own ids, such as a per-run integer like `sequence`. Not taken: not unique across
    the processes of a split run, and re-mapped at every export.
- D4 (default A): field names and times.
  - A (default): Spindle's register: snake_case, `start_us` (microseconds since the Unix epoch,
    the host clock's civil time, as `sent_at_us`) and `duration_us` (as
    `RequestRecord.duration_us`). Nesting checks are integer arithmetic; the exporter writes OTLP's
    start and end as `start_us * 1000` and `(start_us + duration_us) * 1000` nanoseconds.
  - B: OTLP's span JSON as the answer (`startTimeUnixNano`, an `attributes` list). Not taken:
    attributes are untyped key-value lists, so the schema could not hold the label rule, and OTLP
    writes 64-bit integers as strings.
  - C: `at`, a `Timestamp`. Not taken: text whose precision the writer picks.
- D5 (default A): the level of a span.
  - A (default): a new enum `SpanLevel`, `[ingress, command, store, view, binding, external]`,
    each word a `MetricLevel` variant: a span is one observation at the level whose duration
    family times it, so a reader goes from a family's p99 to the spans at that level by the same
    word. The test module holds that each variant is a `MetricLevel` with a `histogram` family in
    `seconds`.
  - B: `MetricLevel` itself, with invariants excluding `admission`, `timer`, `queue` and
    `deployment`. Not taken: measured, the schema accepts a span at `queue` under those
    invariants; an enum is enforced.
- D6 (default A): what a span says about where it ran.
  - A (default): the vocabulary, each optional: `component`, `domain`, `kind`
    (`MetricLabelKind`) and `name`, with the values the duration family at its level gives its
    series (an ingress span: the route's command or view, `kind` `console` without `name` for a
    console request, none of the four for an unrouted one; a store span: `entity` or `event`; a
    binding span: the binding id, `component` the receiving one, `domain` the invoked command's;
    an external span: `<command>/<outcome>`). Two more, each present exactly at its level:
    `access` (`StoreAccess`, `read` or `append`, the two store families) at `store`, `source`
    (`AnswerSource`, that family's own label) at `external`. Nothing else: no entity identity,
    actor, path value, input or payload, the rule of `MetricLabel` (`observe.yaml:644-646`). The
    word `kind` keeps the vocabulary's meaning; OTLP's span kind is the exporter's to set.
  - B: a free attributes map. Not taken: unbounded and untyped.
  - C: a span name text, as OTLP's. Not taken: the exporter derives one from level, access and
    `name`.
- D7 (default A): the result.
  - A (default): `SpanResult`, `[ok, refused, failed]`. `ok`: the step did what it was asked.
    `refused`: the model refused it: a refusing outcome, a request classed `refused` or
    `not-granted`, a view read refused once found. `failed`: the runtime did: a kernel rejection, a
    store failure, an external cause nothing answered, a `5xx` Spindle answered. How a result maps
    to OTLP's status is `story:otlp-trace-export`'s.
  - B: `RequestClass`. Not taken: it classes requests, not steps.
  - C: the outcome's name. Not taken: the record holds the routed one; a later optional field can
    add it.
- D8 (default A): parents and nesting.
  - A (default): a span's parent is the span that caused it: a `command` span's the ingress span
    or the `binding` span that invoked it; a `store` and an `external` span's its command; a
    `binding` span's the command span whose event it carries; a `view` span's the ingress span.
    In the process that answered the request, exactly one span, the ingress span, has no parent,
    every parent is a span of the answer, and every span lies within the root. A span other than a
    `binding` span lies within its parent; a `binding` span starts no earlier than its parent and
    may end after it, because an event is delivered after the command that published it
    committed. In a process that holds only part of a trace, a `binding` span's parent may be held
    by another process (`story:trace-crosses-processes`). `Trace` carries no marker for that: a
    reader recognises a part by its root, a `binding` span whose `parent_span_id` names no span
    of the list. `problems` here checks a whole trace, the answer of the process that answered the
    request (R7, R10 below); `story:trace-crosses-processes` adds the branch for a part.
  - B: a `binding` span under the ingress span, so every span nests in its parent. Not taken: the
    tree would lose which command's event was carried, which is what `story:trace-crosses-processes`
    passes on.
  - Consequence: `story:request-span-tree`'s `children_nest_in_their_parent` ("every span starts no
    earlier than its parent and ends no later", `request-span-tree.md:73`) contradicts its own
    binding placement (`:48-49`); its refresh takes this rule.
- D9 (default A): the request record and its format.
  - A (default): `trace_id` optional, written only by a run that traces (`--observe-traces`,
    `story:request-span-tree`); the format stays `spindle-requests/1`. A run without it writes the
    same records as today. A reader validating with the older schema refuses a record carrying
    the field (measured), and meets one only from a run started with a flag that does not exist
    yet. Not the operator's: nothing a run writes by default changes.
  - B: `spindle-requests/2`. Not taken: every reader breaks for a field that is off by default.
- D10 (default A): fixtures and the rules the schema cannot hold.
  - A (default): two hand-written fixtures and one test module.
    - `ess/fixtures/observe/traces/rally-open-match.json`: one rally `OpenMatch` trace in one
      process, trace id `4bf92f3577b34da6a3ce929d0e0e4736`, start times as offsets from the root's
      `start_us` (`1764547200000000`), every `result` `ok`; `…0n` is `a00000000000000n`. The `binding` spans are rally's
      `west-watches` and `east-watches` (`examples/rally/ess/components.yaml:74-99`). The players'
      store spans are left out: the nouns do not require every step.

      | span | `span_id` | level | `kind`, `name`, `component` | parent | start | duration |
      |---|---|---|---|---|---|---|
      | S1 | `a000000000000001` | ingress | command `rally.table.OpenMatch`, `rally-table` | none | 0 | 1500 |
      | S2 | `…02` | command | command `rally.table.OpenMatch`, `rally-table` | S1 | 40 | 400 |
      | S3 | `…03` | store, `read` | entity `rally.table.Match`, `rally-table` | S2 | 60 | 30 |
      | S4 | `…04` | store, `append` | entity `rally.table.Match`, `rally-table` | S2 | 200 | 80 |
      | S5 | `…05` | store, `append` | event `rally.table.BallMoved`, `rally-table` | S2 | 200 | 80 |
      | S6 | `…06` | binding | binding `west-watches`, `rally-player-west` | S2 | 450 | 300 |
      | S7 | `…07` | command | command `rally.west.ObserveBall`, `rally-player-west` | S6 | 470 | 250 |
      | S8 | `…08` | binding | binding `east-watches`, `rally-player-east` | S2 | 800 | 300 |
      | S9 | `…09` | command | command `rally.east.ObserveBall`, `rally-player-east` | S8 | 820 | 250 |

      Each span's `domain` is the domain of what it names (a binding: of the command it invokes).
      S6 and S8 end after S2 does (D8).
    - `ess/fixtures/observe/requests/traced.json`: a `RequestLog` of that one request as
      `run --observe` lists it, with the trace's `trace_id`.
    - `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs` holds `problems(trace, ir) ->
      Vec<String>`, one line per broken rule below, each line starting with its rule number, over
      the IR loaded as `console_pages.rs` loads it (`:158`). `story:request-span-tree` runs the
      same function on the trees its run answers. The rules:
      - R1 (D3) `trace_id` is 32 lowercase hexadecimal digits. R2 not all 0.
      - R3 (D3) each `span_id` and `parent_span_id` is 16 lowercase hexadecimal digits. R4 not
        all 0. R5 no two spans share a `span_id`.
      - R6 the list holds a span. An empty list gives R6 alone; no other rule is checked.
      - R7 (D8) exactly one span has no `parent_span_id`.
      - R8 (D2) spans are ordered by `start_us`; where two start together, a parent comes before
        its child.
      - R9 (D8) a span at `ingress` has no parent and a span at any other level has one. A held
        parent is at a level the child takes: `command` under `ingress` or `binding`; `store`,
        `external` and `binding` under `command`; `view` under `ingress`.
      - R10 (D8) every `parent_span_id` names a span of the list. R9's level check is not made
        against a parent that is not held.
      - R11 (D8) every span lies within the root: it starts no earlier and ends no later.
      - R12 (D8) a span other than a `binding` span lies within its parent.
      - R13 (D8) a `binding` span starts no earlier than its parent. It may end after it.
      - R14 (D6) `access` is present exactly at `store`. R15 `source` exactly at `external`.
      - R16 (D6) `kind` is one the level takes: `ingress` `command`, `view`, `console` or none;
        `command` `command`; `store` `entity` or `event`; `view` `view`; `binding` `binding`;
        `external` `external`. R18 to R21 are checked only where R16 holds, and R18, R19 and
        R21 are not checked on a `console` span.
      - R17 (D6) an `event` at `store` is appended, never read.
      - R18 (D6) `name` is declared in the IR as its `kind` says: an entity, event, command or
        view by qualified name, a binding by id, an external cause as `<command>/<outcome>`.
      - R19 (D6) `component` is a component of the IR. R21 is checked only where R18 and R19
        hold.
      - R20 (D6) a `console` span names nothing of the model: no `name`, `domain` or
        `component`.
      - R21 (D6) `domain` is the domain of what `name` names (of a binding, the invoked command's),
        and `component` owns it.
  - B: fixtures recorded by a run. Not taken: no run writes a trace before
    `story:request-span-tree`.
  - C: no fixture. Not taken: the fixture check would validate nothing against `Trace`.

## Acceptance

Each case fails before the change, or is named a guard. No case starts a server, makes a network
request or a model call. Each ends within 60 s (each is in process, under 1 s expected), and the
`spindle-cli` test step stays within 120 s. New cases go into `spindle-cli`'s one test binary, in a
new module with one `mod` line, and one vitest case into `ui/src/api/types.test.ts`. A case that names a type the change adds fails before it by not
compiling.

### Specification and projections

- `task check:the_observe_domain_validates` (`Taskfile.yml:439-443`) exits 0 with the nouns, on
  ESS 0.99.2. Guard.
- `task check:the_generated_types_have_no_drift` (`:445-453`) passes on the files
  `task generate:observe` wrote, none edited by hand. Guard: it passes before too.
- The Rust names: `trace_nouns.rs` names `spindle_observe_api::{Trace, Span, TraceId, SpanId,
  SpanLevel, SpanResult, StoreAccess, TraceFormat}` and `RequestRecord::trace_id`, so the
  `spindle-cli` test binary does not compile before the change. The TypeScript names: see UI.
- `task check:every_fixture_answer_validates_against_its_schema` (`:455-476`) validates
  `ess/fixtures/observe/traces/*.json` against the `Trace` bundle and
  `ess/fixtures/observe/requests/*.json`, `traced.json` among them, against `RequestLog`. Before,
  there is no `Trace` schema, and `RequestLog`'s refuses `traced.json` (`'trace_id' was
  unexpected`).

### Rules, `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs`

- `trace_nouns::the_trace_fixture_reads_as_its_specified_type`: the fixture deserialises into
  `spindle_observe_api::Trace` and validates against `spindle.observe.Trace.schema.json` with the
  `jsonschema` validator, as `observe::the_request_log_reads_as_its_specified_type` does
  (`observe.rs:571-600`); the same validator refuses the fixture with one span's `level`
  `queue` (D5) and with a span's `extra` key.
- `trace_nouns::the_trace_fixture_keeps_the_rules_the_schema_cannot`: `problems` on the fixture and
  rally's IR is empty.
  The fixture's S6 and S8 end after their parent S2, so this case is also D8's guard that a
  `binding` span may.
- `trace_nouns::each_broken_rule_is_named`: each mutant of the fixture (D10's table) gives exactly
  the lines listed, each starting with its rule number. Every rule R1 to R21 has at least one
  mutant.

  | mutant | lines |
  |---|---|
  | `trace_id` beginning `4BF9`, upper case | R1 |
  | `trace_id` all 0 | R2 |
  | S3's `span_id` of 15 digits | R3 |
  | S3's `span_id` with a `g` | R3 |
  | S3's `span_id` all 0 | R4 |
  | S5's `span_id` set to S4's | R5 |
  | `spans` empty | R6 |
  | a copy of S1 with `span_id` `a00000000000000a`, placed after S1 | R7 |
  | S3 and S4 swapped in the list | R8 |
  | S3's `parent_span_id` set to S1's (a store span under the ingress span) | R9 |
  | S3's `parent_span_id` removed | R7, R9 |
  | S3's `parent_span_id` `a0000000000000ff`, held by no span | R10 |
  | S8's `duration_us` 800, ending at 1600, after S1 ends | R11 |
  | S3's `duration_us` 500, ending at 560, after S2 ends and before S1 does | R12 |
  | S6's `start_us` offset 30 and `duration_us` 720, placed between S1 and S2 | R13 |
  | S3 without `access` | R14 |
  | S2 with `access` `read` | R14 |
  | S2 with `source` `world` | R15 |
  | S3's `kind` `view` | R16 |
  | S2's `kind` `event` | R16 |
  | S5's `access` `read` | R17 |
  | S7's `name` `rally.west.NoSuch` | R18 |
  | S3's `name` `m1`, an entity identity | R18 |
  | S7's `component` `rally-player-north` | R19 |
  | S1's `kind` `console`, keeping its `name`, `domain` and `component` | R20 |
  | S7's `domain` `rally.east` | R21 |
  | S7's `component` `rally-player-east` | R21 |

- `trace_nouns::an_external_span_carries_its_source` (R15): on the IR of
  `crates/spindle-cli/tests/fixtures/served-review`, which asks external causes
  (`topology.rs:542-544`), a trace of an ingress span, a `probe.review.Submit` command span and
  an `external` span `probe.review.Submit/flagged` with `source` `file`, component `probe`,
  validates against the schema and gives no problem. Without `source` it gives exactly R15. The
  rally fixture has no external cause.
- `trace_nouns::the_span_levels_are_metric_levels` (D5): every variant of `SpanLevel`'s generated
  schema is a variant of `MetricLevel`'s and the level of a `histogram` family in `seconds` in
  `families.json`; read as `console_pages.rs`'s `variants` reads an enum (`:48`).
- `trace_nouns::the_traced_record_names_its_trace`: the one record of `requests/traced.json`
  carries the fixture's `trace_id`, its `operation` is the root span's `name`, and its
  `duration_us` is at least the root span's.

### UI

- `check:ui` (`Taskfile.yml:358`): `vue-tsc` accepts `requestLogShape` with `trace_id`
  (`Shape<T>` requires every field, `ui/src/lib/conform.ts:23-26`), and `ui/src/api/types.test.ts`
  `a request log fixture reads as RequestLog` (`:107-124`) passes over `traced.json`. Before, the
  shape has no `trace_id` and `conform` refuses the record.
- `ui/src/api/types.test.ts`, new case `a trace fixture reads as Trace`: every file of
  `files('traces')` conforms to `traceShape`, a new `Shape<Trace>` in `shapes.ts` whose enums are
  `oneOf(SpanLevel)`, `oneOf(SpanResult)`, `oneOf(StoreAccess)`, `oneOf(TraceFormat)`,
  `oneOf(MetricLabelKind)` and `oneOf(AnswerSource)`; a copy with one span's `level` `queue` is
  refused. `ui/src/api/types.ts` (`:8-26`, `:28-61`) exports `Trace`, `Span`, `TraceId`, `SpanId`,
  `SpanLevel`, `SpanResult`, `StoreAccess`, `TraceFormat` and `MetricLabelKind`, so `vue-tsc`
  fails before the change, when `./generated/types` has none of them. This is the TypeScript
  names' check.

### Documents, `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs`

- `trace_nouns::the_documents_say_traces_are_specified`: reads the files at the workspace root.
  - In `docs/design/observe.md`, the text from `## 9.` to `## 10.` does not hold "later story".
  - The text from `## 10.` to the end holds `spindle.observe.Trace` and `spindle-trace/1`.
  - The `AGENTS.md` row starting `` | `ess/` | `` holds `` `Trace` `` and `traces/`.
  - `CHANGELOG.md` holds `spindle.observe.Trace`, under whatever heading a release later gives
    the entry.

  Before, § 9 says "is a later story" (`docs/design/observe.md:313-314`) and none of the others
  holds the noun.

### Guards

- `observe::the_request_log_lists_a_scripted_sequence_newest_first` (`observe.rs:380`) and
  `observe::the_request_log_reads_as_its_specified_type` pass unchanged: a run writes no
  `trace_id`.
- Every committed request log validates against the new `RequestLog` schema (measured: 5 of 5).
- `task docs-check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- The report names each new case's measured time, and any case over 5 s by name.

## Scope

Every line reference is read at aa7511ea4. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong).

### Files the change lands on

Specification and its checks:

- `ess/domains/observe.yaml`: the domain summary (`:3-9`) names traces; `RequestRecord`
  (`:406-507`) gains `trace_id` after `refused_bound` (`:491-502`); `TraceId`, `SpanId`,
  `SpanLevel`, `SpanResult`, `StoreAccess`, `Span`, `TraceFormat` and `Trace` follow `RequestLog`
  (`:544-567`). Cited. The rule on technical words is about a product's specification; this
  domain already names HTTP statuses and Prometheus (`:351-364`, `:575-581`). Cited.
- `Taskfile.yml`: `OBSERVE_ROOTS` (`:7`) gains `--root spindle.observe.Trace`; the fixture check's
  `for` list (`:462`) gains `Trace`, and one `validate-bundle` line for
  `ess/fixtures/observe/traces/*.json` follows `:476`. `RequestLog`'s line (`:468`) already globs
  `requests/*.json`. Cited.
- Regenerated by `task generate:observe` (`:431-437`): `ess/generated/jsonschema/` (8 new files,
  every `spindle.observe.*` file's digest, `.ess-output/state.json`; measured),
  `crates/spindle-observe-api/` (`types.rs`, `source.schema.json`, `types-report.json`,
  `.ess-output/`), `ui/src/api/generated/` (`types.ts` and the same). Cited.
- `ui/src/api/shapes.ts`: `requestLogShape` (`:192-265`), the record's fields gain
  `trace_id: { ...text, optional: true }`; a new `traceShape` after `topologyShape` (`:284`); the
  import list (`:6-32`) gains the enums it uses. Cited.
- `ui/src/api/types.ts`: the value exports (`:8-26`) gain `MetricLabelKind`, `SpanLevel`,
  `SpanResult`, `StoreAccess` and `TraceFormat`, and the type exports (`:28-61`) gain `Span`,
  `SpanId`, `Trace` and `TraceId`. `MetricLabelKind` is new in the generated TypeScript: no root
  reached it before `Span` did (measured). Cited.

Fixtures and tests:

- `ess/fixtures/observe/traces/rally-open-match.json` (new directory). Cited.
- `ess/fixtures/observe/requests/traced.json` (new; its `path` and `route` as `run --observe` lists
  the rally route of `OpenMatch`). Inferred: the route template is read from the run.
- `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs` (new) and `main.rs` (one `mod` line, beside
  `mod topology;` `:150`); `spindle-observe-api`, `jsonschema` and `spindle-spec` are already
  dependencies of `spindle-cli` (`crates/spindle-cli/Cargo.toml:35`, `:52`, `:56`). Cited.
- `ui/src/api/types.test.ts`: the case `a trace fixture reads as Trace` in
  `the_ingress_answers_match_the_api` (`:106`), with `traceShape` in its imports (`:3-11`). Cited.

Documents:

- `docs/design/observe.md`: § 9's first bullet (`:312-314`) keeps the sample period and says
  per-request traces are in scope, opt-in, in the order D58 A set, without "later story"; § 10
  gains a bullet "A trace is specified, not served yet" (`spindle.observe.Trace`,
  `spindle-trace/1`, D2-D9, the route `story:request-span-tree`'s), and its closing paragraph
  (`:494-501`) names `Trace` and the two fixtures. Held by
  `trace_nouns::the_documents_say_traces_are_specified`. Cited.
- `AGENTS.md:22`: the `ess/` row's `spindle.observe` list gains `Trace`, a request's spans, not
  served yet, and `traces/` among the fixtures. Cited.
- `CHANGELOG.md`: one entry under `## [Unreleased]` (`:7`), `### Added` (`:9`). Cited.

### Details

- Not touched: `crates/spindle-ingress` (its own `Record`, `observe.rs:559-…`, writes no
  `trace_id`), `ui/src/` beyond `api/`, `website/` (nothing a run answers
  changes; `story:request-span-tree` documents the flag and the route), `README.md`,
  `.engineering/planning/`. Cited.
- No `Cargo.toml` change, no new dependency, no tracing or OpenTelemetry crate. Cited.
- No other domain's generated file changes (measured). Cited.

### Would collide with

This story runs alone in its wave. `CHANGELOG.md` (`### Added` under `[Unreleased]`) and
`crates/spindle-cli/tests/spindle-cli/main.rs` (the `mod` list) collide with every story that adds
an entry or a test module. Any change to a `spindle.observe` type rewrites every generated
`spindle.observe.*` file (measured). By name:

- `story:settle-error-keeps-report` (draft): `RequestRecord.unmet`'s summary
  (`observe.yaml:479-490`) and the regenerated files. Cited.
- `story:spindle-spec-cites-source-by-symbol` (draft): the citations of `observe.yaml` and the
  regenerated files. Cited.
- `story:telemetry-frame-capacity` (draft): `Sample` (`:177-214`) where it splits a frame,
  `docs/design/observe.md` and `CHANGELOG.md` (its scope, inferred,
  `telemetry-frame-capacity.md:13,23,92`). Cited.
- `story:spec-inputs-through-symlinks` (draft): `AGENTS.md` (the `spindle-spec` row `:23`, next to
  this story's `:22`, and `:61`; cited), `CHANGELOG.md` and `crates/spindle-cli/tests/spindle-cli/main.rs` (inferred;
  `spec-inputs-through-symlinks.md:9-15,107`). Cited.
- `story:console-span-waterfall` (draft): reads `ess/fixtures/observe/traces/` and the UI's
  `Trace` exports; it `depends_on` this story. No shared write. Cited.
- `story:request-span-tree` (draft): no shared file; it follows this story and takes D8 into its
  nesting case. Cited.
- `story:deployed-queue-gauges` (active): its change to `observe.yaml` is in aa7511ea4; this story
  branches after it. Cited.

### Not in this story

- A route, a flag, a span writer or a recorder (`story:request-span-tree`).
- OTLP export, resource attributes and the mapping of `kind` and `result` to OTLP's
  (`story:otlp-trace-export`).
- Trace context on an envelope, trace flags, `tracestate` (`story:trace-crosses-processes`).
- Span events, links, sampling, persistence of traces across a restart (epic, Not in this epic).
- A console page that shows traces (`story:console-span-waterfall`).
- `problems`' branch for a part of a trace (`story:trace-crosses-processes`, D8).

### Confidence

- High: the nouns validate and generate under ESS 0.99.2, and the schema checks of Acceptance
  behave as stated: measured on a scratch copy with a draft of D1-D9.
- High: each mutant of `each_broken_rule_is_named` gives the lines listed, worked out against D10's
  table and the order of checks R6, R10, R16 and R19 state.
- Medium: R1 to R21 are all `story:request-span-tree`'s trees need; a later story's refresh may
  add an optional field or a rule, which is additive for trace readers.
- Low: none.

## Delivered

Wave 59, unit U1, merged into wave/59 at 3f2f1d45 (unit 473f3f493e, adversary cases c7a99f11c merged at 49e4e90d0, round 2 9e98df21c). `spindle.observe` declares `Trace` (format `spindle-trace/1`), `Span`, `TraceId`, `SpanId`, `SpanLevel`, `SpanResult` and the span labels; `RequestRecord` gains an optional `trace_id` and the request format stays `spindle-requests/1`. The generated JSON Schema, Rust and TypeScript types carry them, `OBSERVE_ROOTS` lists `Trace`, and `ess/fixtures/observe/traces/rally-open-match.json` and `ess/fixtures/observe/requests/traced.json` validate against them. `problems(trace, ir)` in the `trace_nouns` cases holds the rules R1 to R21 the schema cannot hold; each of the 27 mutants of the fixture gives the lines the story lists. The UI reads a trace through `traceShape`. `docs/design/observe.md` § 9 records traces as in scope and opt-in, § 10 names the nouns. No run writes a trace yet.

The adversary found four defects, all fixed in round 2: a span without `kind` skipped R18 to R21 (F1); an ingress span's parent was not checked against R10 (F2); a duplicated span id resolved to the last holder and added R9 and R12 lines against spans placed correctly (F3); the `TraceId` and `SpanId` summaries said the schema holds the id length, which the generated schema does not (F4, reworded: the test rules hold it, ESS 0.99.2 cannot project the bound).

Changed from the plan, during the wave:

- `traced.json` uses rally's route `POST /table/commands/OpenMatch`, status 202, where the plan guessed another.
- `task generate:observe` also rewrote the source digest lines of the four generated files of `spindle-kpi-api`.
- R6 is checked before R1 and R2, and R11 only where the trace has one root.
- The workspace test count rose from 2903 to 2918.
