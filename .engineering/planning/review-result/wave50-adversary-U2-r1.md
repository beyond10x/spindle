---
format: aep.planning-md/3
id: review-result:wave50-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 50 U2
relations:
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
U2 adversary round 1 (an-update-that-writes-the-identity-moves-the-row), cases at fb42c5e06 on adv/w50-u2: CONFIRMED, 2 red
unit: story:an-update-that-writes-the-identity-moves-the-row at 11b9ceb3c (base 5a7e689e5); cases at fb42c5e06
verdict: CONFIRMED
cases: executed 141→146 (spindle-conformance binary; before = after minus the 5 added cases), red 2
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 4 paths (part 6)
needs-coordinator: none

## 1. Diff (11b9ceb3c..fb42c5e06), test files only

```
 .../fixtures/adversary-w50-u2/domains/tags.yaml    | 239 ++++
 .../tests/fixtures/adversary-w50-u2/system.yaml    |  28 +++
 .../tests/spindle-conformance/adversary_w50_u2.rs  | 247 ++++
 .../tests/spindle-conformance/main.rs              |   1 +
```

All under crates/spindle-conformance/tests. No implementation file touched.

## 2. Cases (crates/spindle-conformance/tests/spindle-conformance/adversary_w50_u2.rs)

The in-process HostTarget and ESS's Interpreted run the same steps on fixture adversary-w50-u2 (validated by `ess validate`). Each case compares the answers and the rows of the Tags and Bins views.

- an_each_entry_naming_the_new_identity_updates_the_re_keyed_row: RED
  Steps: CreateTag t1; RenameNoting t1->t2 with each-list [t2]. ESS: renamed, t2 {label one, note n}. Spindle: store Conflict, t1 left in place.
  ```
  left: answers [... "shelf.tags.RenameNoting: target error Unavailable { operation: \"running `shelf.tags.RenameNoting`\", detail: \"shelf.tags.Tag \\\"t2\\\" is at version Some(1), not None\" }"], Tags [{label one, note Null, tag_id t1}]
  right: answers [... "shelf.tags.RenameNoting: renamed / -"], Tags [{label one, note "n", tag_id t2}]
  ```
- a_deleting_each_entry_naming_the_new_identity_removes_the_re_keyed_row: RED
  Steps: CreateTag t1; RenamePurging t1->t2 with each-list [t2]. ESS: renamed, no tags left. Spindle: renamed, t2 still listed.
  ```
  left:  Tags [{label one, note Null, tag_id t2}]
  right: Tags []
  ```
- an_each_entry_beside_a_re_key_skips_the_old_identity_and_writes_a_third_tag: GREEN
- a_decimal_identity_re_keys_by_its_value: GREEN. Moving 1 to 1.0 is the collision; after a move to 2.50 the bin is found as 2.5.
- the_synthesised_re_key_scenarios_answer_as_the_interpreter: GREEN, for both the unit's adversary-re-key fixture and this one.

The red output above is from the first run, of these cases alone: `cargo nextest run -p spindle-conformance -E 'test(~adversary_w50_u2::)'`, 5 run, 3 passed, 2 failed.

## 3. Suite (after the cases existed)

`cargo nextest run -p spindle-conformance --no-fail-fast`: Summary [40.230s] 146 tests run: 144 passed, 2 failed, 3 skipped; exit 100. The 2 failures are the red cases above.

## 4. Findings

F1 (warning, CONFIRMED, introduced): crates/spindle-kernel/src/execute.rs:2002, case an_each_entry_naming_the_new_identity_updates_the_re_keyed_row.
`self.affect(outcome, entity, &identity, &stored.row)` builds the `affects:` writes against the store as it was before the re-key. An updating `each:` element that names the new identity finds no row, so it adds a second `expected: None` creation of t2 to the group. The group then conflicts, and the command fails with a store error where ESS answers `renamed`. ESS re-keys `work.next` first and only then runs `set_effects::apply`/`elements`, which update the row now held under t2.
- What reaches it: any validated model whose re-keying `updates:` carries an `each:` over the same entity, through run, play or deploy, when the list names the new identity. The synthesised suite does not hit it.
- Origin: the case is also red at base, because the base has no re-key at all. The conflict and the divergence come from the unit's re-key write group.
- Fix: hand `affect` a view in which the old identity is removed and the new identity holds `after`. Then an element naming the new identity updates the subject's own Change, or, for a deleting entry, drops that Change and leaves the Remove.

F2 (warning, CONFIRMED, introduced): crates/spindle-kernel/src/execute/affects.rs:301 (reached from execute.rs:2002), case a_deleting_each_entry_naming_the_new_identity_removes_the_re_keyed_row.
A deleting `each:` element that names the new identity is skipped, because `held` comes from the scan before the re-key. The renamed row survives under t2, while ESS removes it. It has the same cause as F1, is reached the same way and has the same fix.

## 5. Attacked and not broken

- Collision onto a held identity, and onto the row's own identity (Decimal 1 to 1.0): refused as `taken`, as ESS does.
- `each:` naming the old identity is excepted on both sides; `each:` on a third row agrees, events included.
- Decimal identity spelling (2.50 found as 2.5): agrees.
- Synthesised conform suites of both re-key fixtures (outcomes, events, views): no divergence.
- Real view path (HostTarget `listed_with`), not only `store.scan`: the moved row is listed once under its new identity.
- IndexedDB `commit_all` (indexeddb.rs:677): stages per key and rolls back the whole group; a Remove and a Commit of different keys do not interact. Host and telemetry wrappers forward the group whole.
- Concurrent write to the old identity: the Removal carries `expected: stored.version`, so the store conflicts, as before.
- Optional input as the new identity: ESS's validator refuses `Optional<String>` into a String identity unless a conversion is declared, so it was not reachable without contriving one.
- Retry, dead letter and replay: no retry on Conflict in the kernel or the host (D3). The restart replay on SQLite is covered by the unit's case. The PostgreSQL lane was not run by me.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path> (this file)

Also: an ESS 0.99.2 source copy, ess-execute-0.99.2.rs, written to the same scratch directory and deleted. No base or mutant tree copy was made.

## 7. Findings block

```findings
- file: crates/spindle-kernel/src/execute.rs
  line: 2002
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: affects of a re-keying update are built against the store before the re-key, so an updating each-element naming the new identity adds a second creation of it and the group conflicts where ESS answers renamed and updates the re-keyed row
- file: crates/spindle-kernel/src/execute/affects.rs
  line: 301
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: a deleting each-element naming the new identity is skipped because the re-keyed row is not held in the pre-re-key scan, so the renamed row survives where ESS removes it
```
