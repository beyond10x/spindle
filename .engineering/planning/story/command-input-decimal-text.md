---
format: aep.planning-md/3
id: story:command-input-decimal-text
kind: story
status: implemented
title: A Decimal is read and written on the wire as the decimal string ESS publishes
tags:
- from-finding
relations:
- informed_by: review-result:w12-u2-adversary-1
- serves: vision:spindle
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
  path: crates/spindle-cli/src/egress.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/egress.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-host/src/view.rs
- confidence: cited
  path: crates/spindle-ingress/src/answer.rs
- confidence: cited
  path: crates/spindle-ingress/src/console.rs
- confidence: cited
  path: crates/spindle-ingress/src/lib.rs
- confidence: cited
  path: crates/spindle-ingress/src/wire.rs
- confidence: cited
  path: crates/spindle-ingress/tests/fixtures/locker/domains/cabinet.yaml
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w49_u5.rs
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/binding_shapes.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/decimal_wire.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/main.rs
- confidence: cited
  path: crates/spindle-kernel/src/execute.rs
- confidence: cited
  path: crates/spindle-kernel/src/typed.rs
- confidence: cited
  path: crates/spindle-kernel/tests/fixtures/decimal-text/domains/till.yaml
- confidence: cited
  path: crates/spindle-kernel/tests/fixtures/decimal-text/system.yaml
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_expressions.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_w49_u5.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/decimal_text.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: cited
  path: docs/design/spindle.md
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
- confidence: cited
  path: website/docs/concepts/specification.md
- confidence: cited
  path: website/docs/reference/cli.md
- confidence: cited
  path: website/docs/status.md
revision: 18
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T20:40:20Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "proposed", to: "active", at: "2026-11-29T20:40:21Z", actor: "human:operator", revision: 15, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "active", to: "implemented", at: "2026-11-30T03:59:31Z", actor: "human:operator", revision: 18, decided_on: {"recorded":{"test_result":2,"review_outcome":11}}}
---
# A Decimal is read and written on the wire as the decimal string ESS publishes

## Outcome

A command input admits a `Decimal` as the decimal string ESS publishes (`"amount": "1.50"`) and
still as a JSON number. Every `Decimal` spindle writes on an HTTP wire is a decimal string in ESS's
published grammar: view rows (plain and aggregate), a command's answer (its response, error fields
and published payloads), the console's event list and instance history, and the egress webhook's
fields. A client ESS generates in Go or TypeScript then reads and writes spindle's `Decimal`s as it
reads and writes them for ESS's own servers. The stored form does not change. Lines are read at
8e674418b (`wave/49`).

## Why

ESS's JSON wire mapping writes every `Decimal` as a decimal string (`ess-gen` `src/types.rs:133-135`
and `:665`, `DECIMAL_PATTERN` `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$` at `:170`, ESS 0.99.2;
`website/docs/guides/generate-artifacts.md:450-452`, "decimal strings"). Its generated Go reads one
with `decimalAt`, "a decimal string" (`ess-synth` `src/go/http.rs:1327`), its generated TypeScript
answers a `Decimal` as its decimal string (`schema-contract` `src/realize/ts.rs:276-277`), and its
generated Rust server refuses a JSON number there (`ess-synth` `src/rust/json.rs:807-827`,
`decimal_at`). ESS keeps this mapping.

Spindle departs from it on both sides today. The input check admits a `Decimal` only as a JSON
number (`crates/spindle-kernel/src/execute.rs:299` `check_input` at `:2663-2690`, through
`crates/spindle-kernel/src/typed.rs:206-212` and `primitive` `:371-384`, which asks ESS's
`Primitive::admits`, `ess-domain` `src/types.rs:2930-2958`, a number only), so a command carrying
`"amount": "1.50"` answers 400 `"1.50" is not a Decimal` though the published schema admits it.
Every answer writes the number the kernel holds: `crates/spindle-ingress/src/wire.rs:34-37` keeps
a primitive as held, `crates/spindle-host/src/view.rs:1257-1285` writes an aggregate `Decimal` as
its binary64, and `crates/spindle-ingress/src/answer.rs:806-811`,
`crates/spindle-ingress/src/console.rs:464` and `:508`, and `crates/spindle-cli/src/egress.rs:488-495`
write event payloads raw. `crates/spindle-ingress/tests/spindle-ingress/binding_shapes.rs:14-16`
leaves `rent` out of every view because the projected schema would refuse the number. Only
`crates/spindle-channel/src/route.rs:628-647` writes a `Decimal` literal as a decimal string.

Requested by a model author running an ESS-generated client against spindle. First filed from
`review-result:w12-u2-adversary-1` (finding on `typed.rs`, pre-existing), widened here to the whole
wire.

## Decisions

- D1: the stored form does not change. The kernel holds a `Decimal` as a JSON number with its
  spelling kept (`decimal_identity.rs:213-242`; serde_json `arbitrary_precision`, switched on by the
  `exact-numbers` default feature of `crates/spindle-observe-api/Cargo.toml:16-17` and
  `crates/spindle-kpi-api/Cargo.toml:15-16`). A decimal string input is stored as the number of the
  same spelling (`"1.50"` as `1.50`). Why: rows rank numbers by exact value
  (`view.rs:1505-1531`), identities are keyed by one spelling (`typed.rs:126`, `spelled`), the
  SQLite, PostgreSQL and browser stores hold a row as JSON, and the conformance target compares the
  kernel's semantic values with ESS's interpreter, which reads a `Decimal` as a number
  (`crates/spindle-conformance/src/target.rs:1103`, `node`). No durable row is migrated.
- D2: the input side is one walk in the kernel, before the check. A new `typed::decimals`, beside
  `typed::integers` (`typed.rs:38-121`) and through the same shapes (`Optional`, newtypes, `List`
  elements, `Map` values, struct members, a union's payload), turns every string at a `Decimal`
  position that matches `DECIMAL_PATTERN` into a JSON number of the same spelling. `execute`
  (`execute.rs:298-312`) runs it before `check_input`, so invariants on a newtype of `Decimal` and
  `typed::integers` read the number as today. A string the pattern refuses (`"1.5x"`, `"1e2"`,
  `"01.5"`, `".5"`, `""`) is left as is and refused by `check_input` as today, naming the field.
  `Primitive::admits` and `typed::primitive`, shared by view parameters (`view.rs:667`), seeds
  (`crates/spindle-cli/src/seed.rs:636`), decision rules (`crates/spindle-host/src/decisions.rs:585`)
  and tick context settings (`crates/spindle-cli/src/ticks.rs:186`), do not change. Every command
  entry (ingress, `run --stdin`, channel bindings, the Node export, the wasm host) passes
  `execute`, so all take the string, and the channel's literal (`route.rs:628-647`) is now admitted.
  This departs from ESS's interpreter, which takes a `Decimal` only as a number
  (`Primitive::admits`, `ess-domain` `src/types.rs:2938`, `(Self::Decimal, Node::Number(_))`; a
  `Node::Text` is `None`). The reason: the interpreter reads semantic values, and the wire that a
  client sends is ESS's published schema, which types a `Decimal` as a decimal string
  (`ess-gen` `src/types.rs:665`), read and written so by ESS's generated Go and TypeScript clients
  (`ess-synth` `src/go/http.rs:1327`, `schema-contract` `src/realize/ts.rs:276-277`). The conformance
  comparison cases keep sending numbers (`crates/spindle-conformance/src/target.rs:1103`, `node`),
  so spindle and the interpreter are still compared on the inputs both read.
- D3: spindle keeps admitting a JSON number for a `Decimal`, where ESS's generated Rust server
  refuses one (`decimal_at`). The departure is recorded: callers that send numbers today (the
  `--stdin` line protocol, the existing tests, a client written before this change) keep working,
  and a number is an exact value in spindle (D1), so nothing is lost by reading it.
- D4: the output side is one function in the ingress. `wire::value` (`wire.rs:34-51`) writes a
  `Decimal` number as a string: its JSON spelling where that matches `DECIMAL_PATTERN`, else ESS's
  `Number::exact_text` (`ess-primitives` `src/facts.rs:465-474`), so `2.0` stays `"2.0"`, `1e2`
  becomes `"100"`, and an aggregate's binary64 (an `avg`) becomes Rust's shortest round-trip
  spelling of it (`facts.rs:472`, `format!("{value}")`: `2.3333333333333335`, never an exponent,
  never a long binary expansion). It already reaches view rows (`answer.rs:414-433`, `wired`, plain
  and aggregate), the response and error fields (`answer.rs:1046-1111`). No command answers a
  `Decimal` response today: a response is minted (`crates/spindle-kernel/src/execute.rs:2484-2490`,
  `draw_response`) and the kernel mints no `Decimal` (`crates/spindle-kernel/src/mint.rs:396-400`),
  so the response writer is covered by a unit case, not by a fixture. A new `wire::decimals(ir, fields, values)` applies the same conversion to
  a message by its declared fields without renaming them, used by the published payloads
  (`answer.rs:806-811`), the console's event list and history (`console.rs:464`, `:508`) and the
  egress webhook (`egress.rs:488-495`; `egress::plan`, `:96`, holds the IR, `Lane`, `:77`, takes the
  event's fields). `mod wire` is private (`crates/spindle-ingress/src/lib.rs:94`), so `lib.rs` gains
  `pub use wire::decimals;` beside the other exports (`:96-109`), and `egress.rs` in
  `crates/spindle-cli`, which already depends on `spindle-ingress`
  (`crates/spindle-cli/Cargo.toml:40`), calls `spindle_ingress::decimals`. Renaming payload members
  to wire names stays with `story:wire-names-everywhere`.
- D5: what stays a number, by choice. The kernel and the host (`Executed`, `Host::listed_with`,
  `view.rs:1267-1285`), so the conformance runs keep comparing semantic values; the `--stdin` and
  `play` line output (`crates/spindle-cli/src/lines.rs:260-275`, `:409`, `:479`), which prints the
  kernel's values under declared names as the conformance target reads them; events carried between
  spindle's own component processes (`spindle-channel`); the observe and metrics routes, which carry
  no model value (`crates/spindle-ingress/src/observe.rs`, `crates/spindle-observe-api`). The Node
  export and the wasm host hand on the router's bytes (`crates/spindle-node/src/export.rs:243`,
  `crates/spindle-wasm/src/worker.rs:151`), and the control process proxies the ingress body, so
  they follow the ingress unchanged.
- D6: who the change breaks. Inside the repository nothing reads a `Decimal` as a number on the
  wire: the console UI declares no `Decimal` and renders a cell with `String()`
  (`ui/src/screens/ViewScreen.vue:20-21`; `ui/src/api/shapes.ts` checks spindle's own API), no
  recorded JSON fixture holds one, and nothing under `examples/` declares one. The audience that
  breaks is outside: a client that read a `Decimal` from an answer as a JSON number, and every
  external receiver of the egress webhook, whose `fields` carry a string where they carried a
  number (D8). The `CHANGELOG.md` entry is marked breaking and names both. The one docs sentence is
  `website/docs/concepts/specification.md:195`, which today ends "An `Integer` is answered as an
  integer, a `Decimal` as ESS writes it."; it becomes "… a `Decimal` as a decimal string, as ESS's
  published schema types it."
- D8 (decided by the coordinator, 2026-11-29): the decimal string covers the whole wire spindle
  writes, the console's event list and instance history and the egress webhook's `fields`
  included. Option not taken: HTTP answers only (view rows and command answers), keeping the
  console and the webhook on numbers; it was not taken because a model's `Decimal` would then have
  two spellings on spindle's outbound surfaces, and the webhook is an outbound contract a receiver
  generated from ESS's schema reads as a string.
- D9 (decided by the coordinator, 2026-11-29): the egress body's format id becomes
  `spindle-egress/2` (`crates/spindle-cli/src/egress.rs:50`, `FORMAT`), so a receiver can tell the
  new encoding of `fields` from the old one; the shape of the body is otherwise unchanged. Every
  place that names `/1` says `/2`: the module doc `egress.rs:5`, the help of `--environment`
  `crates/spindle-cli/src/cli.rs:255` (and the generated `website/docs/reference/cli.md:118`), the
  status row "Published events posted to a webhook" `crates/spindle-docs/src/status.rs:502`,
  `website/docs/concepts/environment-and-admission.md:174-180` (which also says that a `Decimal` in
  `fields` is a decimal string), `README.md:249`, the `crates/spindle-cli/` row of `AGENTS.md:40`
  ("one `spindle-egress/1` body per event"), the design record `docs/design/spindle.md:433` (the
  row "published events posted to a webhook"), and the format case
  `crates/spindle-cli/tests/spindle-cli/egress.rs:388`. `story:run-reads-cloudspec-environment`
  edits the same line `AGENTS.md:40`; this story merges after it and re-applies only its token
  (`/1` to `/2`) on the merged line.
- D7: a status row "Decimals on the wire" is added to `crates/spindle-docs/src/status.rs` after the
  row "Path variables of every scalar type" (`:401-407`), naming
  `decimal_wire.rs::a_view_row_answers_a_decimal_as_a_decimal_string`; the generated
  `website/docs/status.md` and `website/data/status.json` are regenerated.

## Acceptance

Kernel cases are pure over `MemoryStore`; ingress cases call `Surface` in process over the
`locker` fixture (`crates/spindle-ingress/tests/fixtures/locker`), as `binding_shapes.rs` does
(`surface` `:88`, contract validator `:146-191`), with no listener and no network. The egress case
runs `b10x-spindle run` with a stub webhook on 127.0.0.1, as the rest of its module does; no
external network. Each case ends within 60 s; the kernel, ingress and spindle-cli test steps stay
within 120 s.

- `decimal_text::a_decimal_input_in_its_published_spelling_is_admitted` (kernel, fails before): a
  command input `"1.50"` for a `Decimal` field is admitted; the row and the event hold the number
  `1.50`; a JSON number `1.5` still is admitted and held as `1.5`.
- `decimal_text::a_decimal_string_at_any_depth_is_admitted` (kernel, fails before): `"2.50"` for a
  newtype of `Decimal` with an invariant `>= 0` is admitted and `"-1"` refused by the invariant;
  `["1.5", 2]` for a `List<Decimal>` and a struct member `"0.25"` are admitted as numbers.
- `decimal_text::a_decimal_input_that_is_not_a_decimal_is_refused_400` (kernel, guard: these were
  refused before too): `"1.5x"`, `"1e2"`, `"01.5"`, `".5"` and `""` are refused `InvalidInput`
  naming the field.
- `decimal_wire::a_view_row_answers_a_decimal_as_a_decimal_string` (ingress, fails before): the
  fixture gains `rent` in its view fields (the `fields` anchor of `AllLockers`,
  `cabinet.yaml:126-141`, holds no `rent` at 8e674418b); a locker rented with `"rent": "12.50"`
  reads `"rent": "12.50"`, one rented with `12.5` reads `"12.5"`, and every answer validates
  against the schema ESS projects.
- `decimal_wire::a_command_answer_publishes_a_decimal_as_a_decimal_string` (ingress, fails before):
  the event `locker.cabinet.LockerRented` gains a field `rent: Decimal` (`cabinet.yaml:117-120`
  holds only `locker_id`) and `RentLocker`'s `rented` branch publishes `rent: input.rent` beside
  `locker_id` (`cabinet.yaml:74-76`); the answer to `RentLocker` with `"rent": "12.50"` carries
  `published[0].payload.rent == "12.50"`.
- `wire::tests::a_decimal_response_field_is_a_decimal_string` (unit case in the test module of
  `crates/spindle-ingress/src/wire.rs`, `:95`; fails before: `wire::value` keeps a primitive as
  held, `wire.rs:36-37`): `wire::fields`, the function `Written::response` calls
  (`answer.rs:1106-1108`), over the locker IR loaded with `spindle_spec::load` of
  `CARGO_MANIFEST_DIR/tests/fixtures/locker`, as `binding_shapes.rs:35-43` loads it, with the
  declared fields of `locker.cabinet.Locker` (`rent: Decimal`). The `Map` is parsed from text with
  `serde_json::from_str`, so under `arbitrary_precision` the number keeps its spelling (`json!`
  would spell `12.50` as `12.5` and `1e2` as `100.0`): `{"rent": 12.50}` answers
  `"rent": "12.50"`, and `{"rent": 1e2}` answers `"100"`.
- `decimal_wire::an_error_field_answers_a_decimal_as_a_decimal_string` (ingress, fails before:
  error fields go through `wire::value` too, `answer.rs:1046-1104`): the fixture gains an error
  `locker.cabinet.RentNegative` with a field `rent: Decimal`, and `TouchLocker` a branch
  `rent-negative` with `when: rent < 0`, `error: locker.cabinet.RentNegative` and
  `payload: {locker.cabinet.RentNegative: {rent: input.rent}}`, shaped as
  `examples/rally/ess/domains/table.yaml:105-109`. Sent `"rent": "-12.50"`, `TouchLocker` answers
  the refusal with `rent == "-12.50"`, validated against the projected schema. Every existing
  caller of `TouchLocker` sends a rent of at least 0 (`rented`, `binding_shapes.rs:193-204`;
  `crates/spindle-cli/tests/spindle-cli/binding_shapes.rs:167-178`, `12.5`) and stays on
  `touched`.
- `decimal_wire::an_aggregate_decimal_is_a_decimal_string` (ingress, fails before): a new aggregate
  view summing `rent` over lockers holding `12.50` and `0.25` answers `"12.75"`, and over `12.5`
  and `0.5` answers `"13"`.
- `decimal_wire::console_events_carry_a_decimal_string` (ingress, fails before): the console's event
  list and the locker's history carry `"rent": "12.50"`.
- `decimal_wire::a_malformed_decimal_string_is_answered_400` (ingress, guard): `"rent": "1.5x"`
  answers 400 naming `rent`.
- `a_decimal_field_is_posted_as_a_decimal_string` (fails before): a new test in the existing module
  `crates/spindle-cli/tests/spindle-cli/egress.rs` (no new `mod` line). It serves the locker
  fixture with a binding written into its scratch directory with the specification's digest, as
  `crates/spindle-cli/tests/spindle-cli/binding_shapes.rs:125-140` does, and an `[egress]` table
  binding `locker.cabinet.LockerRented` to the test's stub webhook (`egress.rs:179-195`,
  `environment`); `run` (`egress.rs:304-312`) takes the specification and binding as arguments
  instead of the `SPEC` and `BINDING` constants (`:21-22`). Sent `RentLocker` with
  `"rent": "12.50"`, the webhook receives `"format": "spindle-egress/2"` and
  `"fields": {"locker_id": …, "rent": "12.50"}`. It ends within 60 s, as the module's other cases
  do (`DELIVERY` 10 s, `:31`).
- `a_committed_event_reaches_the_webhook` (`egress.rs:367-401`, updated, fails before): the format
  it expects at `:388` is `spindle-egress/2`.
- `no_place_names_the_old_egress_format` (fails before; a new test in the existing module
  `crates/spindle-cli/tests/spindle-cli/egress.rs`): reads, from the repository root,
  `crates/spindle-docs/src/status.rs`, `README.md`, `crates/spindle-cli/src/egress.rs`,
  `crates/spindle-cli/src/cli.rs`, `website/docs/concepts/environment-and-admission.md`,
  `AGENTS.md` and `docs/design/spindle.md`, and finds `spindle-egress/1` in none of them and
  `spindle-egress/2` in each.
- `decimal_wire::the_specification_page_names_the_decimal_string` (fails before): reads
  `website/docs/concepts/specification.md` and finds the exact phrase "a `Decimal` as a decimal
  string", and no longer finds "a `Decimal` as ESS writes it".
- `decimal_wire::the_status_row_names_the_decimal_string` (fails before), shaped like
  `story:value-source-through-a-stored-reference`'s status-row case: reads
  `crates/spindle-docs/src/status.rs` from the ingress crate's `CARGO_MANIFEST_DIR` and finds a row
  labelled "Decimals on the wire" whose text holds "as a decimal string"; reads
  `crates/spindle-ingress/tests/spindle-ingress/binding_shapes.rs` and no longer finds, in its
  module doc (`:14-16`), that the views leave out `rent`.
- `a_path_variable_of_each_admitted_type_is_read_as_the_type` (`binding_shapes.rs:357-460`,
  updated): `rent` is now a view field, so the `rent` case expects the row to answer
  `json!("7.25")` (`:331-336` holds `json!(7.25)`), and the exception that lets a row lack `rent`
  (`:420-428`) is dropped. The path segment `7.25` is still read as a number (`surface.rs:2158`).
- Guards, unchanged: `decimal_identity.rs` (`:213-242`, the stored spelling), `ticks.rs:418` (a
  quoted decimal setting stays refused), the other path and query reads of `binding_shapes.rs`, the
  conformance target's cases, and `crates/spindle-cli/tests/spindle-cli/binding_shapes.rs`
  (`:22` serves the locker fixture; it sends `"rent": 12.5` at `:172`, still admitted under D3,
  always on `touched`, and asserts only `locker_id` and `code` of rows, `:189-217`), which needs no
  change.
- `task docs-check` passes with the regenerated status pages and CLI reference.

## Scope

Read at 8e674418b (`wave/49`). Every line is **cited** (read from the tree) or **inferred**.

- `crates/spindle-kernel/src/typed.rs`: new `decimals` beside `integers` `:38-121`; `check`
  `:194-212` and `primitive` `:371-384` read, not changed — cited
- `crates/spindle-kernel/src/execute.rs:298-312` (the walk before `check_input`) — cited
- `crates/spindle-ingress/src/wire.rs:34-51` (`value`), new `decimals` — cited
- `crates/spindle-ingress/src/lib.rs`: `pub use wire::decimals;` among the exports `:96-109`
  (`mod wire` at `:94`) — cited
- `crates/spindle-ingress/src/answer.rs:806-811` (published payloads) — cited
- `crates/spindle-ingress/src/console.rs:464`, `:508` — cited
- `crates/spindle-cli/src/egress.rs:5`, `:50` (`FORMAT`, D9), `:77`, `:96`, `:488-495` — cited
- `crates/spindle-cli/src/cli.rs:255` (the `/2` in the egress help) and the generated
  `website/docs/reference/cli.md:118` — cited
- `website/docs/concepts/environment-and-admission.md:174-180`, `README.md:249`, `AGENTS.md:40`
  (the `spindle-egress/1` token in the `crates/spindle-cli/` row), `docs/design/spindle.md:433` —
  cited
- `crates/spindle-host/src/view.rs:1257-1263`: the doc comment of `answer` says the ingress writes
  the string; code unchanged — cited
- Unit case in the test module of `crates/spindle-ingress/src/wire.rs` (`:95`) — cited
- Tests: `crates/spindle-kernel/tests/spindle-kernel/decimal_text.rs` (new) over a new fixture
  `crates/spindle-kernel/tests/fixtures/decimal-text/` (a newtype of `Decimal` with `>= 0`, a
  `List<Decimal>` and a struct member), `crates/spindle-kernel/tests/spindle-kernel/main.rs` (one
  `mod` line), `crates/spindle-ingress/tests/spindle-ingress/decimal_wire.rs` (new),
  `crates/spindle-ingress/tests/spindle-ingress/main.rs` (one `mod` line) — inferred
- `crates/spindle-cli/tests/spindle-cli/egress.rs`: one new test, `run` `:304-312` taking the
  specification and binding, the format at `:388` — cited; no `mod` line in
  `crates/spindle-cli/tests/spindle-cli/main.rs`
- `crates/spindle-ingress/tests/fixtures/locker/domains/cabinet.yaml`: `rent` added to the view
  fields anchor (`:126-141`); one aggregate view; `LockerRented` gains `rent: Decimal`
  (`:117-120`) and `rented` publishes it (`:74-76`); an error `RentNegative` beside `NoSuchLocker`
  (`:39-42`); a branch `rent-negative` of `TouchLocker` among its outcomes (`:96-100`, before `touched` at `:101`) — cited
- `crates/spindle-ingress/tests/spindle-ingress/binding_shapes.rs:14-16`, `:331-336`, `:420-428`
  — cited
- `crates/spindle-cli/tests/spindle-cli/binding_shapes.rs` (`:22`, `:172`): read, unaffected (see
  Acceptance) — cited
- `website/docs/concepts/specification.md:195` — cited
- `crates/spindle-docs/src/status.rs` (new row after `:401-407`; the egress row `:502`),
  `website/docs/status.md`, `website/data/status.json` (generated) — cited
- `CHANGELOG.md` (breaking entry) — inferred
- Read, not changed: `crates/spindle-kernel/src/values.rs:984-986` (a `Decimal` literal is held as a
  number), `crates/spindle-channel/src/route.rs:628-647`, `crates/spindle-conformance/src/target.rs`,
  `ui/` — cited

Shared files and merge order with the wave's other stories. One total merge order of the wave's
five stories: `story:probes-answer-without-a-caller`, `story:run-reads-cloudspec-environment`,
`story:value-source-through-a-stored-reference`, `story:view-filter-on-optional-field`, this
story.

- `AGENTS.md:40`: shared with `story:run-reads-cloudspec-environment`, which edits the same line;
  this story merges after it and re-applies only the `spindle-egress/1` to `/2` token on the
  merged line.
- `crates/spindle-ingress/tests/spindle-ingress/main.rs`: shared with
  `story:run-reads-cloudspec-environment` (its `secret_header` module between `router` and
  `served`); this story inserts `mod decimal_wire;` between `mod concurrent_reads;` (`:36`) and
  `mod ess_http_shapes;` (`:37`); separate lines.

- `crates/spindle-host/src/view.rs`: shared with `story:view-filter-on-optional-field`
  (`:798-850`, `:925-978`, `:1073-1105`); this story touches only the doc comment `:1257-1263`.
- `website/docs/concepts/specification.md`: shared with `story:view-filter-on-optional-field`
  (`:178-180`); this story changes `:195`.
- `crates/spindle-kernel/src/execute.rs`: shared with
  `story:value-source-through-a-stored-reference` (`:361-373`); this story changes `:298-312`;
  separate hunks.
- `crates/spindle-kernel/tests/spindle-kernel/main.rs`: one `mod` line each with
  `story:value-source-through-a-stored-reference`; this story inserts `mod decimal_text;` after
  `mod decimal_identity;` (`:92`), value-source inserts `related_subject_values` among the
  `related_*` modules (`:123-126`); separate lines.
- `crates/spindle-docs/src/status.rs`, `website/docs/status.md`, `website/data/status.json`: shared
  with `story:value-source-through-a-stored-reference` (row `:278`),
  `story:probes-answer-without-a-caller` and `story:run-reads-cloudspec-environment` (both scope
  `status.rs` and `website/docs/status.md`); each its own row, a separate hunk; the later merge
  regenerates the two generated files after rebasing.
- `crates/spindle-ingress`: `story:probes-answer-without-a-caller` scopes `listener.rs`,
  `observe.rs` and `surface.rs`; this story touches `wire.rs`, `answer.rs` and `console.rs`. No
  shared file — cited from its scope.
- `crates/spindle-cli/src/cli.rs` and the generated `website/docs/reference/cli.md`: shared with
  `story:probes-answer-without-a-caller` and `story:run-reads-cloudspec-environment` (both scope
  them; cloudspec's flags at `cli.rs:411-423`). This story changes only the egress help line
  `:255`; separate hunks; whichever merges later regenerates `cli.md` after rebasing.
- `story:run-reads-cloudspec-environment` also scopes `crates/spindle-cli/src/main.rs`,
  `serve.rs`, a new `cloudspec.rs` and `crates/spindle-cli/tests/spindle-cli/main.rs`; this story
  adds no `mod` line in the spindle-cli test `main.rs` and touches `egress.rs` and the test
  `egress.rs` only — cited from its scope.
- `CHANGELOG.md`: one breaking entry, merged by the coordinator.
- Outside the wave: `story:wire-names-everywhere` (draft) would change the same payload writes
  (`answer.rs:806-811`, `console.rs:464`, `:508`) to wire names; whichever comes later routes them
  through both.

## Delivered

Wave 49, unit U5, merged into wave/49 at 34889277f (unit 866d012b1, fixes 7a46920f8, adversary merge 2853034c4 of c71544f81, round 2 91a71e548 and 70a2763ad). The adversary's red cases: one Decimal value answered two texts (`"100"` for an integral spelling, `"100.0"` for `1e2`); the text `100` read differently from the path and the body; a header read from a Decimal input echoed the spelling sent.

Changed from the plan, during the wave:

- D1 assumed serde_json's `arbitrary_precision`, so that the spelling sent would be kept. It is off in every build of the workspace (`spindle-observe-api` is used with `default-features = false`), and turning it on breaks the binary64 identity the kernel shares with ESS's interpreter (`"0.10"` and `1e-1` are one value). Decided instead: a Decimal on the wire is the text serde_json writes for its binary64, one text per value: `"12.50"` is answered `"12.5"`, an integral value carries `.0` (`"100"`, `100` and `1e2` are `"100.0"`; an aggregate of 13 is `"13.0"`), an integer no binary64 carries is the one it rounds to, and where that text would hold an exponent it is ESS's exact text (`1e20` is `"100000000000000000000"`), matching ESS's published decimal pattern.
- A header read from an input goes through `wire::input`, so it carries the value's text.
- `adversary_expressions::odd_inputs_compute_as_the_interpreter_computes_them` sends `"0.1x"`, which both refuse, where it sent `"0.10"`, which is now the stated departure.
- `binding_shapes.rs` shares its helpers with `decimal_wire.rs`; the locker fixture gained `rent` in `LockerRented`, the `RentNegative` error and the `TotalRent` view.
- `spindle-egress/2` is named in `README.md`, `docs/design/spindle.md` and `environment-and-admission.md`.
- Not done: dead letters and replay pass command inputs through as they were sent.
