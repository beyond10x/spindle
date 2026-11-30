---
format: aep.planning-md/3
id: story:view-filter-on-an-omitted-parameter
kind: story
status: implemented
title: A view filter on an omitted optional parameter answers or names its reason
relations:
- serves: vision:spindle
- informed_by: story:view-filter-on-optional-field
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_view_list_parameter.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-host/src/host.rs
- confidence: cited
  path: crates/spindle-host/src/view.rs
- confidence: cited
  path: crates/spindle-host/tests/fixtures/adversary-w51-u1
- confidence: inferred
  path: crates/spindle-host/tests/fixtures/omitted-parameter
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w51_u1.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/omitted_parameter.rs
- confidence: inferred
  path: crates/spindle-host/tests/spindle-host/postgres.rs
- confidence: cited
  path: crates/spindle-ingress/src/answer.rs
- confidence: inferred
  path: crates/spindle-ingress/tests/spindle-ingress/view_parameters.rs
- confidence: inferred
  path: kpi/baseline/runtime.json
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs/status.md
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T06:24:09Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":12}}}
- {from: "proposed", to: "active", at: "2026-11-30T06:24:09Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":12}}}
- {from: "active", to: "implemented", at: "2026-11-30T10:09:25Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":13}}}
---
# A view filter on an omitted optional parameter answers or names its reason

## Outcome

A view read that leaves out an `Optional` parameter its filter compares with
(`session_id == param.session_id`, the read sending no `session_id`) never answers `501`. Where
the filter's value for a row is unknown only because of that missing parameter, the read is refused
`400`, as a refusal of the read's parameters. The refusal names the parameter and gives the two
guarded forms of the filter that make the read answer rows: one that returns no rows when the
parameter is left out, and one that returns every row when it is left out. Memory, SQLite and
PostgreSQL answer the same.

## Why

A consumer on 0.43.0 reported that a bare `session_id == param.session_id` answers `501` when the
read leaves out `session_id`. The consumer keeps a `defined(session_id)` guard as a workaround. A
`501` says that spindle does not implement the read, but ESS's validator accepts this filter.
`story:view-filter-on-optional-field` (wave 49) named the guard for a row that holds no value. It
left the case of a missing parameter unchanged.

What ESS's interpreter answers (`ess` 0.99.22, origin/main `b2953be3f4d`):
`crates/verify/ess-conformance/src/interpret/views.rs:205-215` evaluates the filter for each row.
On `Truth::Unknown` it returns `Err(unsupported())` (`:11-16`). It hides the row instead only for
`absent_text_operands` (`:487-512`, beyond10x/ess#200), which covers an omitted text parameter under
`contains`, `starts_with` or `ends_with`, and for `absent_navigation` (`:273`). An omitted parameter
under `==` makes the comparison unknown for every row it reaches, so the interpreter refuses the read
as unsupported. It returns neither a row list nor an empty list.

What spindle answers today (`15eb37494`, `wave/50`):
- `crates/spindle-host/src/view.rs:673`: an omitted `Optional` parameter is accepted and binds no
  value. A required one is refused at `:674`, and `host.rs:2515` maps that refusal to
  `HostError::Parameters`.
- `view.rs:1250` `truth`: `hidden` holds only for `absent_text_operands` (`:825`) or
  `absent_navigation` (`:803`), the same two cases as ESS.
- `view.rs:1048`: in `holds`, an unknown truth that is not hidden is an `Err` that names the filter.
  The guard it suggests comes from `unguarded_optional_fields` (`:856`), which covers row fields
  only and never a parameter.
- `crates/spindle-host/src/host.rs:4008`: `held` maps that `Err` to `HostError::Unsupported`.
- `crates/spindle-ingress/src/answer.rs:438`: only `HostError::Parameters` is answered `400`, so
  every other error is answered `501` (documented at `:154`).
- Filters are evaluated in the host for every store. No store pushes a filter down.
  `git grep Predicate` finds no match in the store modules.

So spindle gives the same answer as the interpreter: both refuse the read. spindle labels the
refusal "not implemented", although the cause is a read parameter the caller can send.

## Decisions

- D1: the answer is a refusal, as ESS's interpreter answers. spindle does not pick rows the
  interpreter does not pick. It does not treat a missing parameter as "no rows" in the way SQL treats
  NULL, and it does not treat it as "no condition", because either one departs from the interpreter's
  answer.
- D2: the refusal's class. When `truth` is unknown, not hidden, and the filter names a parameter that
  the read left out, `holds` returns a distinct error kind. `held` maps it to
  `HostError::Parameters { view, detail }`, which ingress answers `400`
  (`answer.rs:438`, unchanged). The detail names each omitted parameter and gives both guarded forms
  in YAML flow, written by the same `flow` writer as `guard`, which prints a predicate as a one-line
  flow mapping (`{all: [defined(note), …]}`, `crates/spindle-cli/tests/spindle-cli/view_field_filters.rs:452`;
  `{not: defined(param.tag)}` inside `any:`,
  `crates/spindle-host/tests/fixtures/adversary-w26-u2/domains/bench.yaml:180`):
  - `{all: [defined(param.session_id), <filter>]}`: no rows when `session_id` is left out;
  - `{any: [{not: defined(param.session_id)}, <filter>]}`: every row when it is left out.
  If the filter also has unguarded `Optional` row fields, the detail names those too.
- D3: a filter that is unknown for any other reason (an unguarded `Optional` row field, with no
  parameter left out) keeps its `501` and its message.
- D4: conformance is unchanged. `spindle-conformance/src/target.rs:702-708` maps both `Parameters`
  and `Unsupported` to `TargetError::unsupported`, so the interpreter's `unsupported()` still
  matches. The story names the departure in `CHANGELOG.md`: the HTTP status is `400` where it was
  `501`.
- D5: the check runs per row, as the interpreter's check does. A view whose source holds no row
  answers `200` with no rows, and a row whose filter is decided without the missing parameter
  (`{any: [kind == "x", session_id == param.session_id]}` on a row with `kind == "x"`) is answered,
  as today; only a row the filter cannot decide without the parameter refuses the read.
- D6: the `answer.rs:154` doc and the support statement for view filters in
  `crates/spindle-docs/src/status.rs` (a new row beside "View filters reading parameters and case
  folds", `:343-346`) state the `400`; the generated `website/docs/status.md` and
  `website/data/status.json` are regenerated with `task docs-generate`.
- D7: the story's own fixture, `crates/spindle-host/tests/fixtures/omitted-parameter/`
  (`system.yaml`, `domains/desk.yaml`): an entity `Item` with an `Optional<String>` field
  `session_id` and a `String` field `kind`; views `ItemOfSession` (`session_id ==
  param.session_id`, `session_id` an `Optional<String>` parameter), `KindOrSession`
  (`{any: [kind == "x", session_id == param.session_id]}`), and the two guarded forms of D2 as
  `ItemOfSessionOrNone` and `ItemOfSessionOrAll`. No existing fixture has an `Optional` parameter
  compared bare (`view-field-filters`' `wanted` is a `String`, `tray.yaml:129-165`).

## Acceptance

Bounds: each test this story adds runs under 60 s and the test step stays under 120 s (its time
before and after reported). The PostgreSQL cases sit in `crates/spindle-host/tests/spindle-host/postgres.rs`,
use the lane's database and start no server of their own; they are ignored without
`SPINDLE_TEST_DATABASE_URL`, so the unit reports a run of `slot --timeout 30m task
check:postgres` in which they ran and passed (named in its output, not ignored), with the lane's time.

All cases read the fixture of D7, `crates/spindle-host/tests/fixtures/omitted-parameter/`.

- On memory and SQLite over ingress, and on PostgreSQL through `Host::list_with`,
  `ItemOfSession` is read without `session_id`, with at least one source row whose `session_id`
  is set. Over ingress the answer is `400`; through `Host::list_with` it is
  `HostError::Parameters` with `view` set to `ItemOfSession`. The detail names `session_id` and
  contains, as the flow writer prints them, `{all: [defined(param.session_id), ` and
  `{any: [{not: defined(param.session_id)}, `. Each of the three cases fails before the change
  (`501`, or `HostError::Unsupported`).
- With `session_id` given, `ItemOfSession` answers the matching rows on all three stores, unchanged.
- `ItemOfSessionOrNone` read without `session_id` answers no rows, and `ItemOfSessionOrAll` read
  without it answers every row, on all three stores.
- `ItemOfSession` over an empty source answers `200` with no rows (D5).
- `KindOrSession` read without `session_id`, over a source whose every row has `kind == "x"`,
  answers every row on all three stores; over a source with one row of another `kind`, it is refused
  as `ItemOfSession` is (D5).
- A filter that is unknown only because of a row's `Optional` field, with no parameter omitted,
  still answers `501` with its existing guard message (D3; the existing case
  `view_field_filters.rs:435` stays green).
- An omitted text parameter under `contains` still hides the row (`absent_text_operands`,
  unchanged).
- `task check:conformance` (the conformance run against ESS's interpreter) has the same pass, skip and fail
  counts before and after the change (`conformance.toml`: `skipped = 0`, `known_failed = 0`).
- No view of the D7 fixture whose filter names an omitted `Optional` parameter answers `501`: a test
  reads each of its four views without `session_id` over a source holding a row the filter cannot
  decide, and asserts that no answer is `501`.
- The status row of D6 names the first case, and `task docs-check` passes.
- `task check:kpi` passes on the unit's head: no runtime figure of `kpi/baseline/runtime.json` is worse;
  a figure this change improves is taken with `task kpi:take LANES=runtime` in the same unit, and a
  worse one is fixed in the unit, never taken with `AUTHORIZED_BY`.

## Scope

Derived 2026-11-30 at c9fd6c7ba (`wave/50`). Every line is **cited** (read from the tree) or
**inferred**.

- `crates/spindle-host/src/view.rs`: `holds` (`:1016`, the match at `:1048`), `truth` (`:1250`), a
  new `Read` method that lists the omitted parameters a filter names (beside
  `unguarded_optional_fields`, `:856`), and the detail writer beside `guard` (`:1061`): cited.
- `crates/spindle-host/src/host.rs`: `held` (`:3998-4008`), which maps the new error kind to
  `HostError::Parameters` (`:397`): cited.
- `crates/spindle-ingress/src/answer.rs`: the doc at `:154`. No code change, because `:438`
  already answers `Parameters` with `400`: cited.
- `crates/spindle-conformance/src/target.rs:702-708`: read only, no change: cited.
- `crates/spindle-docs/src/status.rs` (a new row beside `:343-346`) and the generated
  `website/docs/status.md` and `website/data/status.json`: cited.
- Fixture: `crates/spindle-host/tests/fixtures/omitted-parameter/` (new): inferred.
- Tests: a new module `crates/spindle-host/tests/spindle-host/omitted_parameter.rs` and its `mod`
  line in `crates/spindle-host/tests/spindle-host/main.rs`; the PostgreSQL case in
  `crates/spindle-host/tests/spindle-host/postgres.rs`; an ingress case in
  `crates/spindle-ingress/tests/spindle-ingress/view_parameters.rs`: inferred.
- `CHANGELOG.md`: one entry under `[Unreleased]`, shared with the four wave 51 KPI stories, each of
  which adds its own line: cited.
- `kpi/baseline/test.json` (`test.workspace.tests`, exact): this story merges into wave 51 before
  `story:kpi-test-figures`, so the file does not exist yet on its branch and it takes nothing;
  `story:kpi-test-figures` takes the count after the wave's merges, as its D3 says: inferred
  (the order is the wave lead's decision).
- Would collide with: the four KPI stories on `CHANGELOG.md` (one line each) and, through the test
  count, `story:kpi-test-figures` (ordered above). None of them touches `view.rs`, `host.rs`,
  `answer.rs`, `status.rs` or the host's test modules: cited.
- `kpi/baseline/runtime.json`: read by `task check:kpi`; written only if a runtime figure moves
  (acceptance, last bullet): inferred.

## Delivered

Wave 51, unit U1, merged into wave/51 at c3e22b89e (unit 060d9b7dc, adversary merge d73e30949 of e100db359, round 2 2de9e63ed). A view read that leaves out an `Optional` parameter its filter compares with is refused as a refusal of its parameters (`HostError::Parameters`, `400` over ingress) where a row's filter is unknown only through that parameter, naming it and the two guarded forms of the filter, on memory, SQLite and PostgreSQL; it answered `501`. A filter unknown for another reason keeps its `501` (D3).

The adversary found two red cases: a quantifier over a row's absent `Optional` list whose body guards the parameter was answered `400` though sending the parameter leaves the read unknown, and a text parameter that ESS's interpreter excuses under `contains` was named and guarded beside an omitted compared one. Round 2 counts a parameter only where binding it decides the row, names no parameter that only a string operator reads, decides the class over every undecided row so that it no longer follows row order, and tells a read of one row (`Host::view`) to guard the filter rather than send a parameter it cannot carry.

Changed from the plan, during the wave:

- D2 is read narrowly: a parameter counts as left out only where binding it to a value of its type decides the row's filter. The check binds two sample values; a parameter whose type has no sample value (and an ordering against a `Duration`) keeps the read `501`.
- The `501` class wins over the whole read: when any undecided row is unknown for another reason than the omitted parameters, the read is `501`; it is `400` only when every undecided row is unknown through them alone.
- An older adversary case pinned `501` for a `forall` over an omitted list parameter (`adversary_view_list_parameter.rs`); it now asserts the `400` that names `tags` (8dc70aac6 on wave/51). ESS's interpreter refuses that read as well.
- An aggregate's `where:` on an omitted parameter still answers `501`; the story covers view filters.
