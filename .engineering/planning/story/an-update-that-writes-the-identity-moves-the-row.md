---
format: aep.planning-md/3
id: story:an-update-that-writes-the-identity-moves-the-row
kind: story
status: implemented
title: An update that writes the subject's identity moves the row
relations:
- serves: vision:spindle
- informed_by: story:value-source-through-a-stored-reference
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-conformance/tests/fixtures/adversary-w50-u2
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/adversary_w50_u2.rs
- confidence: cited
  path: crates/spindle-conformance/tests/spindle-conformance/main.rs
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: cited
  path: crates/spindle-kernel/src/execute.rs
- confidence: cited
  path: crates/spindle-kernel/src/execute/affects.rs
- confidence: cited
  path: crates/spindle-kernel/src/execute/delete.rs
- confidence: cited
  path: crates/spindle-kernel/tests/fixtures/adversary-re-key
- confidence: cited
  path: crates/spindle-kernel/tests/fixtures/re-key-each
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_re_key.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_related_subject.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/re_key.rs
- confidence: cited
  path: website/data/status.json
- confidence: inferred
  path: website/docs/concepts/specification.md
- confidence: cited
  path: website/docs/status.md
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T04:18:38Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-30T04:18:38Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-30T08:23:34Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
# An update that writes the subject's identity moves the row

## Outcome

An `updates:` outcome whose `sets:` writes the subject's identity field re-keys the row, as ESS's
interpreter does (ess/23, `ResolvedOutcome::identity_write`, ess 0.99.2
`crates/specify/ess-compiler/src/ir.rs:1040-1056`): the row comes to rest under the identity
written, every field `sets:` does not name carried over, and the old identity names nothing. A
later command addressing the new identity finds the row; one addressing the old identity answers
as for an identity no row carries; every view lists the row under its new identity. This holds on
the memory, SQLite and PostgreSQL stores, each checked by a case. The browser's IndexedDB store
gets no case of its own: the claim for it rests on D1 A, which changes no store and uses the write
group of a removal beside other writes that `deletes:` beside `affects:` already commits on every
store (`crates/spindle-kernel/src/store.rs:393-416`, `execute/delete.rs:53-54`).

Today the kernel takes the outcome and writes `sets:` into the row's fields, the identity field
among them, while the row stays under its old identity
(`crates/spindle-kernel/src/execute.rs:1974-2010`): the answer says the command was taken, the old
identity still names the row, now holding a field named like its identity, and the new identity
names nothing. Lines are read at 49631a56b (`wave/49` closed).

## Why

Spindle answers what ESS's interpreter answers. ESS 0.99.2, the version spindle pins
(`Cargo.toml:17-23`), gives a re-key its meaning in its validator
(`crates/specify/ess-domain/src/command/identity_write.rs`, module comment: the row is read under
the identity `instance:` names and comes to rest under the identity `sets:` writes), its
interpreter (`crates/verify/ess-conformance/src/interpret/execute.rs:2321-2349`, `rekeyed`
`:2388-2406`) and its synthesized conformance suite (`synthesize.rs:12098-12115`,
`rekeyed_identity` `:12429-12440`): a `conform` run on a model with a re-key synthesizes cases
spindle answers differently today.

Found by the adversary of wave 49 on `story:value-source-through-a-stored-reference`,
pre-existing at 6f5c8f7c6 (review result `wave49-adversary-U3-r1`). Its two red cases are on the
branch `adv/w49-u3` at 1a38cf2f7: `adversary_re_key::a_re_keying_update_rests_under_the_new_identity`
(fixture `adversary-re-key`) and
`adversary_related_subject::a_re_keyed_profile_reads_through_its_new_identity`.

Any model ESS's compiler accepts reaches the defect through `run`, `play`, `deploy` and the
conformance runner; `crates/spindle-kernel/src/supported.rs` refuses no re-key.

## Decisions

- D1: the write. A: the kernel's supplied-instance branch (`execute.rs:1974-2010`), where
  `outcome.identity_write(ir)` (ess 0.99.2 `ir.rs:1048`) names an entry, commits one write group
  (`Store::commit_all`, `store.rs:393-416`): the removal of the row under the old identity at the
  version read (`Write::Remove`, `expected: Some(stored.version)` as a `deletes:` names it,
  `execute/delete.rs`) and the creation of the row under the new identity (`Write::Commit`,
  `expected: None`), followed by the `affects:` writes, built by `grouped`
  (`execute/affects.rs:483-504`), which puts the events on the last write once and the run's
  scans on the first. B: a new `Write::Rekey` variant, which every store would implement
  (memory `store.rs:1406-1440`, `LogStore` for SQLite and PostgreSQL `sqlite.rs:684-760`,
  IndexedDB `crates/spindle-store-browser/src/indexeddb.rs:677-740`, and the wrappers in
  `spindle-host` and `spindle-telemetry`). **A taken**: no store changes; every store already
  commits a removal and changes of other rows in one group for a `deletes:` beside `affects:`
  (`execute/delete.rs:53-54`).
- D2: the new identity. The value `sets:` wrote for the identity field, read from the row after
  `write` (`execute.rs:1999`), as ESS's `rekeyed` reads it (`interpret/execute.rs:2388-2406`). It is
  taken out of the row's fields, so the row is stored as a created row is: its identity beside its
  fields (a creation writes only `sets:` into `fields`, `execute.rs:1955-1960`; ESS adds the
  identity to a row's facts from its key, `interpret/execute.rs:3254-3258`). Its spelling is the
  store's (`Spelled`, `store.rs:965-990`), so `1.0` and `1` of a `Decimal` identity name one row
  as before. Every re-key that compiles writes its identity from an input field: the required
  collision refusal is found only for an input source (`collision_answer`, ess 0.99.2
  `ir.rs:2173-2182`), and the validator refuses a re-key without one. Where that input is
  absent or `null`, the kernel answers as it answers any `sets:` entry with no value today, and
  this story adds no case for it.
- D3: a new identity another row carries. ESS's validator requires the collision refusal beside
  every re-key (`identity_write.rs` module comment: `when_related: {entity, where: <identity> ==
  input.<field>, exists: true}`), decided before the outcome from the store as it was, the
  record's own row included, so a rename to the identity it carries is that refusal. Spindle
  decides it as it decides every related guard today. A row created under the new identity
  between that decision and the commit makes the creation `expected: None` conflict
  (`store.rs:1230-1243`), so the group is refused whole: `commit_all` (`execute.rs:2038`) returns
  `StoreError::Conflict` and the caller receives that store error, as for any write that conflicts
  today. Nothing retries it: `git grep` at 49631a56b finds no retry on a conflict in
  `crates/spindle-kernel/src/execute.rs` or `crates/spindle-host/src` (the host's `Conflict` at
  `host.rs:701` is raised, not caught). The old row stays under the old identity and nothing rests
  under two rows; a caller that sends the command again gets the collision refusal.
- D4: what the outcome reads. Its `sets:`, payloads and response read the row as it was before the
  outcome (`publish_reads`, `sources` with `Some(&stored.row)`, `execute.rs:1994-2002`), as today;
  its invariants are checked on the row under the new identity (`at_rest`, `execute.rs:2259-2261`);
  its `affects:` select from the store before the outcome (`affect`, `execute/affects.rs:102`).
- D5: no new refusal in `supported.rs`. ESS's validator already refuses the re-keys spindle could
  not run (a struct identity, an entity a declared relation carries, the updating branch of a
  create-or-update pair, `compensates: true`, an identity write in `affects:` or `instances:`;
  `identity_write.rs` module table), and a re-key below `ess/23` is refused by ESS's compiler.
- D6: the status page gains one row under "Execution", "Updates that write the identity", with the
  interpreter comparison as its evidence (`crates/spindle-docs/src/status.rs`, beside "Deleting
  outcomes" `:257-263`); `website/docs/concepts/specification.md` names the re-key in its list of
  outcome effects.

## Acceptance

Cases in the kernel's integration binary (`crates/spindle-kernel/tests/spindle-kernel/`), each
comparing the kernel with ESS's interpreter (`ess_conformance::interpret`) as
`deletes.rs::deletes_agree_with_the_interpreter` does (`deletes.rs:196-300`): the outcome of every
command and the rows under each identity named. No process is started and no specification is
synthesized; each case runs in well under 60 s.

- `adversary_re_key::a_re_keying_update_rests_under_the_new_identity`, carried from
  `adv/w49-u3` at 1a38cf2f7 with its fixture `tests/fixtures/adversary-re-key`: `CreateTag t1`,
  `RenameTag t1 -> t2`, `RelabelTag t2`, `RelabelTag t1`: the outcomes `created`, `renamed`,
  `relabelled`, `no-such-tag`, as the interpreter answers; afterwards `t1` names no row and `t2`
  holds the label `two`, on the memory and the SQLite store: the carried case's `kernel()` builds
  only a `MemoryStore` at 1a38cf2f7, so the unit gives it a second run on a SQLite store in a
  scratch file (the same steps, the same comparison). Fails before on both: `RelabelTag t2`
  answers `no-such-tag` and `t1` holds the row.
- `adversary_related_subject::a_re_keyed_profile_reads_through_its_new_identity`, carried from
  the same commit: the related read through the re-keyed profile answers as the interpreter does.
  Fails before.
- `re_key::a_re_key_onto_a_carried_identity_answers_the_collision`: `CreateTag t1`,
  `CreateTag t2`, `RenameTag t1 -> t2` answers `taken` (`TagTaken`) and writes nothing; `RenameTag
  t1 -> t1` answers `taken` too, as the interpreter answers both.
- `re_key::a_re_keyed_row_keeps_its_other_fields_and_views_list_it_once`: after the rename, the
  interpreter's view `rekey.tags.Tags` lists one row, `tag_id`
  `t2`, with the label it had, and `store.scan(TAG)` answers that one row; the stored row's fields
  hold no `tag_id` (`store.load(TAG, "t2")`).
- `re_key::a_re_key_survives_a_restart_on_sqlite`: the rename on a SQLite file, the store opened
  again: `t2` holds the row, `t1` none, and the events read back are `TagCreated`, `TagRenamed`
  once each.
- `postgres::a_re_key_rests_under_the_new_identity_on_postgres` (run by `task check:postgres`, its
  filter `test(~postgres::)`, `Taskfile.yml:211`): the first case's steps on PostgreSQL; the lane
  stays within its 100 s (54.2 s at 49631a56b's gate).
- `re_key::a_concurrent_creation_of_the_new_identity_refuses_the_whole_group`: a `commit_all` of
  the re-key's two writes against a memory store where another write created `t2` after the
  read: `StoreError::Conflict`, and `t1` still holds the row. Passes before as well: it pins the
  store behaviour D3 relies on, so a later store change that lets the group land half is caught.
- `re_key::a_re_key_racing_a_creation_is_refused_whole`: the kernel executes `RenameTag t1 -> t2`
  against a test store that wraps a `MemoryStore` and, inside `commit_all`, first creates `t2`
  through the inner store, then forwards the group: `execute` returns the store's
  `StoreError::Conflict`, `t1` still holds the renamed row's old fields, and `t2` holds only the
  racing row. Fails before: the kernel writes only `t1`, so no conflict is raised and the command
  is taken.
- The status row (D6) names the first case; `website/docs/status.md` and
  `website/data/status.json` are regenerated on the unit's branch (`task docs-generate`) and
  `task docs-check` passes there; after U2's merge onto `wave/50` (U1 already merged) the
  coordinator regenerates and `task docs-check` passes again.

## Scope

Derived 2026-11-30 at 49631a56b (`wave/49` closed) and ess 0.99.2. Every line is **cited** (read
from the tree) or **inferred**.

- Primary surface: `crates/spindle-kernel`, the supplied-instance branch of an outcome — cited
- `crates/spindle-kernel/src/execute.rs`: the supplied-instance branch `:1975-2010` (the re-key's
  write group and the new identity), the commit `:2024-2040` (the group through `commit_all` where
  the outcome re-keys) — cited
- `crates/spindle-kernel/src/execute/affects.rs`: `grouped` `:483-504` read, not changed — cited
- `crates/spindle-kernel/src/store.rs`, `sqlite.rs`, `postgres.rs`,
  `crates/spindle-store-browser/src/indexeddb.rs`: read, not changed (D1 A) — cited
- Tests: `crates/spindle-kernel/tests/spindle-kernel/adversary_re_key.rs` and
  `crates/spindle-kernel/tests/fixtures/adversary-re-key/{system.yaml,domains/tags.yaml}` (from
  1a38cf2f7), the case `a_re_keyed_profile_reads_through_its_new_identity` in
  `crates/spindle-kernel/tests/spindle-kernel/adversary_related_subject.rs` (from 1a38cf2f7), a new
  `re_key.rs`, one case in `crates/spindle-kernel/tests/spindle-kernel/postgres.rs`, and the `mod`
  lines in `crates/spindle-kernel/tests/spindle-kernel/main.rs` — cited (the carried files) and
  inferred (the new ones)
- Docs: one row in `crates/spindle-docs/src/status.rs` beside "Deleting outcomes" `:257-263`;
  `website/docs/concepts/specification.md`, the list of outcome effects; `CHANGELOG.md` — inferred
- Not touched: `crates/spindle-kernel/src/supported.rs` (D5), `crates/spindle-host`,
  `crates/spindle-cli` — cited
- Generated pages, regenerated with `task docs-generate` on this unit's branch:
  `website/docs/status.md` and `website/data/status.json` (from `status.rs`,
  `crates/spindle-docs/src/main.rs:9`) — cited
- Shared with U1 of this wave: `CHANGELOG.md` (one entry each: this one under Fixed, U1's under
  Added), `crates/spindle-docs/src/status.rs` (a new row near `:257-263` here, the row at
  `:503-508` there, about 240 lines apart), and the generated `website/docs/status.md` and
  `website/data/status.json`, which both units regenerate — cited. Order: this unit merges after
  U1 (depends on U1 for merge order only); the coordinator regenerates the pages on `wave/50` after
  this merge and runs `task docs-check` there.
- Tests also: the SQLite run of the carried `adversary_re_key` case and the racing-creation case's
  wrapping test store live in the test files named above — inferred

## Delivered

Wave 50, unit U2, merged into wave/50 at f8465313a (unit 11b9ceb3c, adversary merge 231cbdad6 of fb42c5e06, round 2 952bf9925). The two red re-key cases of wave 49's U3 adversary (1a38cf2f7) were carried and are green, with a SQLite run added. This round's adversary found two red conformance cases where an `each:` entry names the new identity: an updating entry created the row a second time and the command failed with a store conflict, and a deleting entry was skipped and left the row. `affect` now reads the state after the re-key, so the entry updates or removes the moved row, as ESS's interpreter does; two kernel cases on memory and SQLite hold it.

Changed from the plan, during the wave:

- `execute/affects.rs` and `execute/delete.rs` changed beside `execute.rs` (round 2).
- A `null` written as the identity leaves the row where it is, as the story says for a missing value; no case covers it (D2).
- IndexedDB has no case of its own; the re-key there rests on the write group every store already commits atomically (D1 A).
- The wave gate found one allocation more per update that keeps its identity (`runtime.rally.allocations` 109665 against the baseline 109581, taken on U3's branch without this unit); 539c75265 spells the identity only where the row moves, and all 15 runtime figures equal the baseline again.
