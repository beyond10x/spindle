---
format: aep.planning-md/3
id: story:view-filter-on-optional-field
kind: story
status: implemented
title: A view filter on an Optional field names the guard that answers it
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/tests/fixtures/view-field-filters/domains/tray.yaml
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w49_u4.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/view_field_filters.rs
- confidence: cited
  path: crates/spindle-host/src/view.rs
- confidence: cited
  path: website/docs/concepts/specification.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T20:40:20Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "proposed", to: "active", at: "2026-11-29T20:40:20Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "active", to: "implemented", at: "2026-11-30T03:59:30Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":11}}}
---
# A view filter on an Optional field names the guard that answers it

## Outcome

A view whose filter compares an `Optional` field of the row with a parameter or a literal
(`session_id == param.session_id`) keeps being refused `501` for a row that holds no value in that
field, as ESS's interpreter refuses it, and where the comparison is the whole filter or a conjunct
of its top-level `all:`, the refusal now names the form that answers the rows:
`{all: [defined(session_id), session_id == param.session_id]}`. That guarded form, with a
parameter, answers exactly the rows that hold the value, as ESS's interpreter answers it. The page
on view filters says so in one sentence. Lines are read at 8e674418b (`wave/49`).

## Why

Requested by a model author whose view lists the items of one session, where a row's session is
set only once the item is dialled. Seen on 0.25.0: the read answered `501` "the filter
`session_id == param.session_id` is unknown for a row, so the model does not determine the rows it
holds" (`crates/spindle-host/src/view.rs:976-977`). The model author asked that an absent field
never match.

ESS answered the question this story waited on (checked by the coordinator on ESS 0.99.22): ESS
keeps a comparison with an absent operand `Unknown` (`ess-primitives` `src/predicate.rs:2241-2244`
at 0.99.2; `website/docs/reference/predicates.md:55` at 0.99.22), and its interpreter refuses the
whole read on an `Unknown` filter (`ess-conformance` `src/interpret/views.rs:214` and `:223` at
0.99.2, after the two hiding rules at `:210` and `:213`). "Absent never matches" is written today
as `filter: {all: [defined(session_id), session_id == param.session_id]}`; the order of the two
terms does not matter; the infix `defined(x) and …` does not parse; `coalesce` is not admitted in a
view filter. The archived `story:view-filter-absent-optional` reached the same answer for literals
and `now` (ESS's question VF-1). Spindle already serves the `defined` guard with a literal
(`crates/spindle-cli/tests/fixtures/view-field-filters/domains/tray.yaml:116-122`,
`cards.tray.Noted`).

So spindle does not depart from ESS here: what changes is that the refusal and the docs tell the
model author the form ESS answers.

## Decisions

- D1 (decided 2026-11-29 on ESS's answer, relayed by the coordinator): neither option. Option A
  (follow an ESS release that defines absent as no match and bump the pin) has no release to
  follow: ESS keeps `Unknown`. Option B (spindle hides the row itself, as it hides rows for
  `absent_navigation`, `crates/spindle-host/src/view.rs:803-819`, and records the departure) would
  answer rows ESS's interpreter refuses and break the agreement case
  `field_filters_agree_with_the_interpreter`
  (`crates/spindle-cli/tests/spindle-cli/view_field_filters.rs:472-502`). Which rows a filter
  holds does not change; the pin stays at ESS 0.99.2.
- D2: the refusal names the guard, only where the guard is right. Where a filter is `Unknown` for a
  row, `holds` (`view.rs:943-979`) looks for comparisons that read a field of the source row
  declared `Optional` that the row does not hold (not a parameter, not a path through a reference)
  and that stand in one of two places: the comparison is the whole filter, or it is a conjunct of
  the filter's top-level `all:`. There, adding `defined(<field>)` as a conjunct leaves exactly the
  rows without the field out and keeps every other row's answer. Then the text appends, after
  today's sentence:
  - whole filter: `; a row that holds no <field> is left out where the filter guards it:
    {all: [defined(<field>), <filter>]}`;
  - top-level `all:` conjunct: `; a row that holds no <field> is left out where defined(<field>)
    is one more term of the filter's all:`;
  one `defined(…)` per such field, in the order the filter reads them, `<filter>` as the filter
  prints today. Any other shape (the comparison under `any:`, `not:`, a quantifier, or nested
  below the top level) keeps today's text: wrapping it in `all: [defined(…), …]` would drop rows an
  `any:` holds through its other terms. Where the unknown has another cause (an `Optional`
  parameter left out, a `now` with no clock), the text stays as today too. The fields come from one
  new method beside `Read::absent_navigation` (`view.rs:798-846`), returned by `truth`
  (`view.rs:1079-1105`) with the truth it returns now.
- D3: the docs. `website/docs/concepts/specification.md:178-180` ("A filter ESS leaves unknown for
  a row … refuses the read as ESS's interpreter does.") gains one sentence: to leave out a row that
  holds no value in an `Optional` field, write the filter `{all: [defined(<field>),
  <comparison>]}`, in either order, or add `defined(<field>)` to a filter's top-level `all:`.
- D4: nothing else changes: no pin bump, no new hiding rule, the `501` status and the start of the
  refusal text stay, so `text_filters.rs:320` and the check in `view_field_filters.rs:424-429`,
  which match on part of the text, pass unchanged.

## Acceptance

Each case starts one served run (`Tray::open`, `view_field_filters.rs:248`), reads over loopback
only, and ends within 60 s; the module's test step stays within the 120 s budget.

- `a_guarded_parameter_comparison_answers_the_rows_holding_the_value` (guard: passes before the
  change. For `c1` and `c5` `defined(note)` is `False`, and ESS's conjunction folds `False` with
  anything to `False` (`ess-primitives` `src/predicate.rs:2167-2169`, Kleene `and`), so `holds`
  answers `Ok(false)` at `view.rs:970-972` and never reaches the refusal at `:973-978`; `defined`
  and a comparison of a field with a parameter are leaves `run` already serves,
  `specification.md:149-158`): the fixture gains `cards.tray.NotedAs`, a `wanted:
  String` parameter and `filter: {all: [defined(note), note == param.wanted]}`, and
  `cards.tray.AsNoted`, the same two terms in the other order. `wanted=keep` answers `c2` and `c4`,
  `wanted=toss` answers `c3`, `wanted=none` answers no row, each equal to the rows ESS's
  interpreter answers (`Tray::agrees`, `view_field_filters.rs:323-335`); `c1` and `c5` hold no note
  and are in no answer.
- `a_bare_comparison_on_an_optional_field_names_the_guard` (fails before the change): the fixture
  gains `cards.tray.NoteIs`, `wanted: String` and `filter: note == param.wanted`. Read with
  `wanted=keep` it answers `501`, ESS's interpreter refuses it (`Tray::interpreted` is `None`), and
  the text names `defined(note)` and `all:`. `cards.tray.NotedKeep` (`note == "keep"`,
  `tray.yaml:124-128`) answers `501` naming `defined(note)` too; this extends
  `an_absent_optional_field_is_decided_as_ess_decides_it` (`view_field_filters.rs:413-430`).
- `a_conjunct_comparison_names_the_extra_term` (fails before the change): the fixture gains
  `cards.tray.OpenNoteIs`, `wanted: String` and `filter: {all: [archived == false, note ==
  param.wanted]}`. Read with `wanted=keep` it answers `501` (`c1` is not archived and holds no
  note), ESS's interpreter refuses it, and the text names `defined(note)` and "one more term of
  the filter's all:".
- `an_any_filter_keeps_today_s_refusal` (guard: passes before the change, and must keep passing):
  the fixture gains `cards.tray.KeepOrUrgent`, `filter: {any: [note == "keep", priority >= 5]}`.
  Read, it answers `501` (`c1` holds no note and priority 1, so the filter is `Unknown`), ESS's
  interpreter refuses it, and the text is today's: it contains "is unknown for a row" and does not
  contain `defined(`.
- `a_negated_comparison_keeps_today_s_refusal` (guard: passes before the change, and must keep
  passing): the fixture gains `cards.tray.NotKeep`, `filter: {not: note == "keep"}` (the `not:`
  form of `tray.yaml:96`). Read, it answers `501` (`c1` holds no note, so the filter is
  `Unknown`), ESS's interpreter refuses it, and the text is today's: it contains "is unknown for a
  row" and does not contain `defined(`. With the `any:` case it stands for every shape D2 leaves
  out (`any:`, `not:`, a quantifier, nesting); the `Optional` parameter and `now` causes keep their
  existing cases (`parameter_literal_filters.rs`, `text_filters.rs:320`).
- `field_filters_agree_with_the_interpreter` (`view_field_filters.rs:472-502`, guard): `READS`
  (`:55`) lists the six new views with their parameters, and every view still agrees with ESS's
  interpreter, `NoteIs`, `OpenNoteIs`, `KeepOrUrgent` and `NotKeep` refused on both sides.
- `the_filter_docs_name_the_defined_guard` (fails before the change): reads
  `website/docs/concepts/specification.md` and finds `defined(<field>)` in the paragraph that says
  a filter ESS leaves unknown refuses the read.
- `an_unread_filter_is_still_refused_whole` (`view_field_filters.rs:457-470`) and
  `text_filters.rs:320` pass unchanged.

## Scope

Read at 8e674418b (`wave/49`). Every line is **cited** (read from the tree) or **inferred**.

- `crates/spindle-host/src/view.rs`: `Read` methods `:798-846` (new method beside
  `absent_navigation` `:803-819`), `holds` doc `:925-942` and refusal `:973-978`, `truth`
  `:1073-1105` — cited
- `crates/spindle-cli/tests/fixtures/view-field-filters/domains/tray.yaml`: six views after
  `:124-128` — cited
- `crates/spindle-cli/tests/spindle-cli/view_field_filters.rs`: constants `:35-51`, `READS`
  `:53-76`, `:413-430`, new cases — cited
- `website/docs/concepts/specification.md:178-180` — cited
- `CHANGELOG.md` — inferred
- Not touched: `Cargo.toml`, `Cargo.lock` (no pin bump, D1), `crates/spindle-docs/src/status.rs`
  (no status row changes; the row "View filters read through a reference", `:305-308`, is not
  about this) — cited

Shared files and merge order with the wave's other stories:

- `crates/spindle-host/src/view.rs` is shared with `story:command-input-decimal-text`, which
  touches only the doc comment of `answer` (`:1257-1263`); this story changes `:798-850`,
  `:925-978` and `:1073-1105`; separate hunks.
- `website/docs/concepts/specification.md` is shared with `story:command-input-decimal-text`
  (`:195`); this story changes `:178-180`; separate hunks.
- `CHANGELOG.md`: one entry, merged by the coordinator.
- One total merge order of the wave's five stories: `story:probes-answer-without-a-caller`,
  `story:run-reads-cloudspec-environment`, `story:value-source-through-a-stored-reference`, this
  story, `story:command-input-decimal-text`.
- No file shared with `story:value-source-through-a-stored-reference`,
  `story:probes-answer-without-a-caller` or `story:run-reads-cloudspec-environment`: their scopes
  name no file this story touches (they share only `CHANGELOG.md`) — cited from their scopes.

## Delivered

Wave 49, unit U4, merged into wave/49 at ab108a5b4 (unit f38494151, adversary merge 34d06ae99 of 75e573c93, round 2 5b7940d08). The adversary's red cases: the hint named only the Optional fields the first refused row lacked, so following it on a filter whose rows lack different fields still left the read refused; the guarded form printed a text literal unquoted (`"1"` read back as a number, `"a, b"` split the flow sequence) and a field operand as `{fact: kind}`, so neither compiled when pasted back.

Changed from the plan, during the wave:

- The guard names every Optional field the filter's comparisons read (as the whole filter or as a top-level `all:` term), in reading order, skipping a field a top-level `defined(...)` already guards.
- D2 said the refusal shows the filter "as the filter prints today"; the guarded form is written in ESS's document form (`Predicate::to_node`) as one-line YAML flow instead, a text left unquoted only where YAML reads it back unchanged.
- A top-level term of another shape (`any:`, `not:`, a quantifier) contributes no field; a row left unknown by such a term keeps today's text, as D2 says.
- Four unit cases for `guard` in `view.rs`, one of them failing when the several-fields branch is deleted.
