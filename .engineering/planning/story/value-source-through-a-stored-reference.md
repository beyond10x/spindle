---
format: aep.planning-md/3
id: story:value-source-through-a-stored-reference
kind: story
status: implemented
title: A value source reads through a reference stored on the subject row
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-kernel/src/execute.rs
- confidence: cited
  path: crates/spindle-kernel/src/supported.rs
- confidence: cited
  path: crates/spindle-kernel/src/values.rs
- confidence: cited
  path: crates/spindle-kernel/tests/fixtures/adversary-related-subject/domains/desk.yaml
- confidence: cited
  path: crates/spindle-kernel/tests/fixtures/adversary-related-subject/system.yaml
- confidence: inferred
  path: crates/spindle-kernel/tests/fixtures/related-subject
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_related_subject.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/related_subject_values.rs
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs/status.md
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T20:40:20Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "proposed", to: "active", at: "2026-11-29T20:40:20Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":10}}}
- {from: "active", to: "implemented", at: "2026-11-30T03:59:29Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":11}}}
---
# A value source reads through a reference stored on the subject row

## Outcome

A value `{related: {via: <field>, field: <read>}}` (or `field: state`) in `sets:` or an event
payload, whose `via` is a reference field stored on the subject row (`Campaign.caller_id` of the
row `subject.campaign_id` names), is served by `b10x-spindle run`: one hop, the reference read from
the subject row as the store held it before the outcome, the named row read from the store as it
was then. An absent `Optional` reference leaves the value absent, as the chain through the input
does. Every answer and every written row agrees with ESS's interpreter on the same steps, checked
by a case shaped like `crates/spindle-kernel/tests/spindle-kernel/related_chain_values.rs`. The
status row that says a chain starting at the subject stays refused
(`crates/spindle-docs/src/status.rs:278`) says what is served now. Lines are read at 8e674418b
(`wave/49`).

## Why

Requested by a model author whose dial item takes the caller id of its campaign. Seen on 0.25.0:
the command was refused as unsupported ("the value source … of the row subject.campaign_id
names").

Today `supported.rs` admits `RelatedField` and `RelatedState` only with `via:
ResolvedRelatedVia::Input` (`crates/spindle-kernel/src/supported.rs:918-930`); a subject-rooted
`via` falls to the refusal at `:943`. At run time `values.rs` reads the same two sources only
through the input (`crates/spindle-kernel/src/values.rs:444-462`) and refuses every other source at
`:493-495`; the pre-read of related rows takes its first address from the input alone
(`values.rs:52-144`, `read_input` at `:111`).

ESS's IR carries the form: `ResolvedRelatedVia::Subject { field, type_ref }`, "a field of the
addressed entity, as it was immediately before the outcome" (`ess-compiler` `src/ir.rs:1832-1842`
at ESS 0.99.2). ESS's interpreter reads it in `Reads::related`
(`ess-conformance` `src/interpret/execute/determined.rs:117-130` at 0.99.2): the stored reference
of the row before the outcome, or on a `creates:` branch, which has no row before, the input field
the branch fills that field from (`creation_input`, `:215-237`). The ESS guide states the same
(`website/docs/guides/specify/values-and-views.md:112-128` at 0.99.2), and from ess/22 the
reference may be `Optional` (`ess-compiler` `src/resolve.rs:3677-3679`). Spindle already reads a
subject-rooted reference for a `when_related:` guard (`crates/spindle-kernel/src/execute.rs:984-1020`,
`Run::reference`), so the kernel holds the read; only the value path lacks it.

## Decisions

- D1: one hop. `RelatedField` and `RelatedState` with `via: ResolvedRelatedVia::Subject` and an
  empty `through` are admitted in `sets:`, event payloads and their struct members
  (`supported.rs:922-930` admits the input form there). In an error's fields the subject form stays
  refused: it was not asked for. A reference typed as a list stays refused, as for the input. A
  chain that starts at the subject (`via: [<field>, <hop>]`) stays refused by name: it was not asked for, and ESS reads it through
  the same loop (`determined.rs:142-171`), so a later story admits it in `supported.rs` alone.
- D2: where the reference is read. On a branch whose subject is held, from the subject row as the
  store held it before the outcome: `Addressed::stored`, loaded at `execute.rs:361-372` before
  `crate::values::related` runs at `:373`. `values::related` (`values.rs:52-144`) takes that row
  beside the input and pre-reads the row the stored reference names into `Related`, as it does for
  an input; `Sources::related` (`values.rs:600-662`) takes its first address from an input field or
  from the before row's field.
- D3: on a `creates:` branch, which holds no row before, the reference is the input field the
  branch fills the subject field from, as ESS's
  `creation_input` reads it (`determined.rs:215-237`); where the branch fills the field from
  anything else, an `Optional` reference is absent and the value is left absent, and a required
  one names no row and gives no value, as ESS's `sent_reference` reads no value
  (`determined.rs:619-631`).
- D4: absence and refusals, each as ESS answers it (`determined.rs:132-141`, `stored_reference`
  `:635-654`): an `Optional` reference the row holds no value in, or holds `null` in, leaves the
  value absent and the outcome goes on; a required reference the row holds none in, and a
  reference that names no row, give no value: the command is refused `no_value` and nothing is
  written, as `values.rs:628-639` does for a chain; a held reference that is not a value of its
  type is refused as the request's, as `values.rs:640-645` does for a hop.
- D5: a row of an entity another component owns is read where its owner's store is reached, and
  only there, as for the input form (`website/docs/concepts/specification.md:95-101`); this story
  adds no route between processes.
- D6: the status row `crates/spindle-docs/src/status.rs:278` ("Values read through two rows")
  replaces its last sentence "A chain that starts at a field of the subject stays refused." with:
  "A value {related: {via: <field>, field}} reads through a reference stored on the subject the
  same way, one hop, the subject as the store held it before the outcome, and on creates: the
  input the branch fills the field from; a chain that starts at the subject stays refused." The
  generated `website/docs/status.md:47` and `website/data/status.json:212` (the row labelled "Values read through two rows", its detail at `:210`) are regenerated, not
  edited.

## Acceptance

A new module `crates/spindle-kernel/tests/spindle-kernel/related_subject_values.rs` over a new
fixture `crates/spindle-kernel/tests/fixtures/related-subject` (a `Campaign` with a `caller_id`;
an `Item` storing a required `campaign_id` and an `Optional` `backup_id`, both naming a
`Campaign`), built like `related_chain_values.rs` (`kernel` `:97`, `interpreted` `:160`): each case
runs its steps on the kernel over `MemoryStore` and on ESS's `Interpreted` target and compares
answers and written rows. Pure, no network; each case ends within 60 s and the module adds well
under a second to the kernel's test step, which stays within 120 s.

- `a_value_reads_through_a_reference_stored_on_the_subject` (fails before the change: refused as
  unsupported): `Dial` updates an item, `sets: {caller_id: {related: {via: campaign_id, field:
  caller_id}}}` and publishes it with the campaign's `state`; the event and the row hold the
  campaign's caller and state, equal to the interpreter's.
- `an_absent_optional_reference_on_the_subject_leaves_the_value_absent` (fails before): an item
  with no `backup_id`; the value read through `backup_id` is left out of the row and the event, and
  the outcome is taken, as the interpreter answers.
- `a_stored_reference_naming_no_row_gives_no_value` (fails before): the campaign the item names is
  deleted; `Dial` is refused `no_value`, nothing is written, as the interpreter answers.
- `the_reference_is_read_before_the_outcome` (fails before): `Move` sets `campaign_id` from its
  input and reads `caller_id` through `campaign_id` in the same outcome; the value is the caller of
  the campaign the item named before, as the interpreter answers.
- `a_creating_branch_reads_the_reference_from_its_input` (fails before): `CreateItem` fills
  `campaign_id` from `input.campaign_id` and reads `caller_id` through `campaign_id`; the created
  row holds the caller of the campaign the input names, as the interpreter answers.
- `a_creating_branch_that_does_not_fill_the_reference_reads_no_row` (D3, fails before: refused as
  unsupported): `CreateItem` fills `campaign_id` from its input and leaves `backup_id` unfilled, and
  reads `backup_caller` through `backup_id`; the created row and the event leave `backup_caller`
  out and the outcome is taken, as the interpreter answers (`creation_input` finds no `sets:`
  entry, `determined.rs:231`, so `sent_reference` reads `Absent` for the `Optional` reference).
- `related_subject_values_agree_with_the_interpreter` (fails before): every case's steps, answers
  and rows compared with the interpreter's in one pass.
- `a_chain_from_the_subject_stays_refused` (guard): a command reading
  `{related: {via: [campaign_id, owner_id], field: …}}` is refused as unsupported, naming the value
  source.
- `related_values.rs`, `related_chain_values.rs` and `adversary_related_values.rs` pass unchanged
  (guard).
- `related_subject_values::the_status_row_names_the_subject_read` (fails before the change): reads
  `crates/spindle-docs/src/status.rs` (from the kernel crate's `CARGO_MANIFEST_DIR`, as
  `crates/spindle-cli/tests/spindle-cli/periodic_bindings.rs:349-357` reads a website page) and
  finds that the row "Values read through two rows" (`:278`) no longer holds "A chain that starts
  at a field of the subject stays refused." and holds D6's sentence "reads through a reference
  stored on the subject the same way, one hop".
- `task docs-check` passes with the regenerated `website/docs/status.md` and
  `website/data/status.json`.

Untested by choice, each named:

- D1, a list-typed `via` on the subject: not tested. Whether ESS's compiler admits a list `via`
  for a value source at all is not established (its guide says it does not,
  `website/docs/guides/specify/values-and-views.md:124-126` at ESS 0.99.2, but it says the
  same of `Optional<…>`, which the compiler admits from ess/22, `resolve.rs:3677-3679`), so no
  fixture is written with one; `supported.rs` keeps the list check it applies to the input form (`:930`).
- D1, the subject form in an error's fields: not tested; it stays refused by the same arm that
  refuses it today (`supported.rs:943`).
- D3, a required reference a creating branch fills from anything but its input: not tested; the
  `Optional` case above takes the same path in `creation_input` and differs only in
  `sent_reference`'s last line (`determined.rs:630`).
- D4, a held reference that is not a value of its type, and a required reference a stored row holds
  no value in: not tested; the store holds only rows the kernel checked against their entity, so
  neither can arise without writing past the kernel. The code path is the one `values.rs:628-645`
  takes for a hop.
- D5, a row of an entity another component owns: not tested here; the read goes through the same
  `load` (`values.rs:84-98`) that
  `related_chain_values.rs::a_chain_through_another_component_s_row_is_checked_at_every_hop`
  (`:369-429`) covers.

## Scope

Read at 8e674418b (`wave/49`). Every line is **cited** (read from the tree) or **inferred**.

- `crates/spindle-kernel/src/supported.rs`: the comment and arm `:918-930`; the fallback `:943`
  read, not changed — cited
- `crates/spindle-kernel/src/values.rs`: `related` pre-read `:41-144`, the value arms `:444-462`,
  the fallback `:493-495` read, `Sources::related` `:600-662` — cited
- `crates/spindle-kernel/src/execute.rs:361-373`: the held row passed to `values::related` —
  cited; `Run::reference` `:984-1020` read, not changed — cited
- `crates/spindle-kernel/tests/spindle-kernel/related_subject_values.rs` (new),
  `crates/spindle-kernel/tests/spindle-kernel/main.rs` (one `mod` line),
  `crates/spindle-kernel/tests/fixtures/related-subject/` (new) — inferred
- `crates/spindle-docs/src/status.rs:278` — cited; `website/docs/status.md:47`,
  `website/data/status.json:212` (the row labelled "Values read through two rows", its detail at `:210`) (generated) — cited
- `CHANGELOG.md` — inferred
- Not touched: `crates/spindle-conformance/src/target.rs:989-1008` (lists only guard inputs),
  `crates/spindle-host` — cited

Shared files and merge order with the wave's other stories:

- `crates/spindle-kernel/src/execute.rs` is shared with `story:command-input-decimal-text`, which
  changes `:298-312` (the input walk); this story changes `:361-373`; separate hunks. This story
  merges before it.
- `crates/spindle-kernel/src/values.rs`: only this story changes it in the wave
  (`story:command-input-decimal-text` reads `:984-986` and leaves it).
- `crates/spindle-kernel/tests/spindle-kernel/main.rs`: one `mod` line each with
  `story:command-input-decimal-text`; this story inserts `mod related_subject_values;` among the
  `related_*` modules (`:123-126`, between `related_rows_quantifier` and `related_values`),
  decimal inserts `decimal_text` after `decimal_identity` (`:92`); separate lines.
- `crates/spindle-docs/src/status.rs` and its generated `website/docs/status.md` and
  `website/data/status.json` are shared with `story:command-input-decimal-text` (a new row),
  `story:probes-answer-without-a-caller` and `story:run-reads-cloudspec-environment` (both scope
  `status.rs` and `website/docs/status.md`): each changes its own row, a separate hunk; whichever
  merges later regenerates the two generated files after rebasing, never merges them by hand.
- One total merge order of the wave's five stories: `story:probes-answer-without-a-caller`,
  `story:run-reads-cloudspec-environment`, this story, `story:view-filter-on-optional-field`,
  `story:command-input-decimal-text`.
- `CHANGELOG.md`: one entry, merged by the coordinator.
- No file shared with `story:view-filter-on-optional-field` — cited from its scope.

## Delivered

Wave 49, unit U3, merged into wave/49 at 83b055b4e (unit f579cc9a7, adversary merge ca7f8c481 of 1a38cf2f7, round 2 cfcb58eab). The adversary's cases against ESS's interpreter, on memory and SQLite, were green for the subject read; two red cases showed a pre-existing defect (an update that writes the subject's identity leaves the row under the old identity), filed as a draft, and stay on `adv/w49-u3`.

Changed from the plan, during the wave:

- D3 and the acceptance case of a creating branch that does not fill the reference cannot be built: ESS's compiler (0.99.2) refuses a `creates:` branch that reads through a reference it does not fill from its input (`[conflicting_declaration] ... a creates: outcome has no row before it`). The case `a_creating_branch_that_does_not_fill_the_reference_reads_no_row` asserts that refusal instead.
- `execute.rs` `sources()` also reads a reference that is the subject's own identity field (`addressed`), as ESS's `selected_subject` and `creation_input` do.
- A status row may name several tests, each checked by the docs check; the row "Values read through two rows" names `related_subject_values.rs::related_subject_values_agree_with_the_interpreter` beside the chain test.
- The module comment of `values.rs` lists the subject-rooted form.
