---
format: aep.planning-md/3
id: review-result:wave38-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 38 U1
relations:
- reviews: story:refused-bound-marks-an-unknown-commit
revision: 1
---
unit: story:refused-bound-marks-an-unknown-commit; head 080eca526 plus 9a8e3f9cb (adv/w38-u1)
verdict: NEEDS-CHANGE
cases: executed 274→278, red 2
origin: introduced 1 / pre-existing 1 / undecided 0
wrote-outside-worktree: 6 paths (part 6)
needs-coordinator: none

## 1. Diff (worktree, against 080eca526)

```
 .../tests/spindle-ingress/adversary_w38_u1.rs      | 390 +++++++++++++++++++++
 .../spindle-ingress/tests/spindle-ingress/main.rs  |   1 +
 2 files changed, 391 insertions(+)
```
Both are test files. No implementation file touched; no mutant written to the tree.

## 2. Cases added (crates/spindle-ingress/tests/spindle-ingress/adversary_w38_u1.rs)

Setup: the host's fixtures `retry` (`record-filing`, `on_failure: retry`) and `adversary-w35-u3`
(`record-filing`, `on_failure: {escalate}`), served over an observing `Listener::bind_reading`;
the ledger's store is a memory store whose next commits answer as scripted: `Landed` (the commit
lands, then `StoreError::Unknown`, as a PostgreSQL COMMIT applied after the deadline fired),
`Backend`, `Busy`.

| case | asserts | now |
|---|---|---|
| `a_refused_bound_command_shows_in_the_event_log_by_its_absence_alone` (:293) | website concept page: a command under `refused_bound` shows in `GET /api/events` by its absence alone | RED |
| `a_marked_entry_has_a_dead_letter_marked_the_same` (:320) | `RefusedBound.committed` summary: "its dead letter is marked the same" | RED |
| `a_store_rejection_whose_commit_is_known_has_no_committed_key` (:347) | Backend x5: `kind: "store"`, attempts 5, no `committed` key; one series `refusal="store"` | green |
| `a_retried_command_whose_last_attempt_is_unknown_is_marked_and_counted_as_store` (:369) | Busy then Landed: whole entry equals `{..., "kind":"store","committed":"unknown","attempts":2}`; one series `refusal="store"` 1 | green |

Red output, first run of these cases alone
(`SLOT_TIMEOUT=20m cargo nextest run -p spindle-ingress --test spindle-ingress -E 'test(/adversary_w38_u1::/)'`):

```
    Starting 4 tests across 1 binary (250 tests skipped)
        PASS [   0.010s] (1/4) ... adversary_w38_u1::a_retried_command_whose_last_attempt_is_unknown_is_marked_and_counted_as_store
        PASS [   0.010s] (2/4) ... adversary_w38_u1::a_store_rejection_whose_commit_is_known_has_no_committed_key
        FAIL [   0.010s] (3/4) ... adversary_w38_u1::a_marked_entry_has_a_dead_letter_marked_the_same
    panicked at crates/spindle-ingress/tests/spindle-ingress/adversary_w38_u1.rs:335:5:
    assertion `left == right` failed: the committed field's summary says the entry's dead letter is marked the same: {"dead_letters":[]}
      left: []
     right: [String("unknown")]
        FAIL [   0.010s] (4/4) ... adversary_w38_u1::a_refused_bound_command_shows_in_the_event_log_by_its_absence_alone
    panicked at crates/spindle-ingress/tests/spindle-ingress/adversary_w38_u1.rs:307:5:
    assertion `left == right` failed: the concept page says a command listed under refused_bound shows in GET /api/events by its absence alone; this one, marked committed unknown, landed: {"events":[... {"command":"filing.ledger.Record","component":"ledger","event":"filing.ledger.Recorded","payload":{"filing_id":"f-1"}}, ...]}
      left: [Object {"at": ..., "command": String("filing.ledger.Record"), "component": String("ledger"), "event": String("filing.ledger.Recorded"), ...}]
     right: []
     Summary [   0.011s] 4 tests run: 2 passed, 2 failed, 250 skipped
```
Both red preconditions (`kind == "store"`, `committed == "unknown"`) passed; each fails on the
document's claim only.

## 3. Suite (after the cases exist)

`SLOT_TIMEOUT=20m cargo nextest run -p spindle-ingress --no-fail-fast`:
```
    Starting 278 tests across 2 binaries
     Summary [  12.152s] 278 tests run: 276 passed, 2 failed, 0 skipped
        FAIL ... adversary_w38_u1::a_marked_entry_has_a_dead_letter_marked_the_same
        FAIL ... adversary_w38_u1::a_refused_bound_command_shows_in_the_event_log_by_its_absence_alone
exit 100
```
`<before>`: the same run with my file deselected (`-E 'not test(/adversary_w38_u1::/)'`):
`274 tests run: 274 passed, 4 skipped`, exit 0. Slowest new case 0.010 s.

## 4. Findings

F1. website/docs/concepts/observe.md:100-101, NEEDS-CHANGE, pre-existing, warning.
- Measured: adversary_w38_u1.rs:307, red. "`GET /api/events` lists only the events the run
  committed, so a refused command shows there by its absence alone" is false for an entry marked
  `committed: unknown` whose commit landed: its event is listed.
- Reached by: a PostgreSQL bound command whose deadline fired after COMMIT and the server applied
  it, the story's own scenario (`StoreError::Unknown` from eventlog's `UnknownCommit`).
- Origin: the same sentence is at 581437b3b (git show), and the base listed the same entry
  unmarked; not run against the base. The unit rewrote this paragraph to say a marked command
  "may have been written" and kept the conclusion that contradicts it; the file is in the story's
  scope. Fix: "... so a refused command shows there by its absence, except one marked
  `committed: unknown`, whose events are listed where its commit landed."

F2. ess/domains/observe.yaml:934 (`RefusedBound.committed` summary; copied into the generated
schemas and types), CONFIRMED, introduced, note.
- Measured: adversary_w38_u1.rs:335, red. A binding with `on_failure: {escalate: ...}` keeps no
  dead letter (host.rs `lettered`: `escalation.is_none()`), so a marked entry has none "marked
  the same". The same holds for a store that keeps no dead letters (`Failed::not_kept`).
- Reached by: any escalating binding whose store answers a commit unknown (fixture
  `adversary-w35-u3` on a PostgreSQL store).
- Fix: "and its dead letter, where one is kept, is marked the same", then `task generate:observe`.

## 5. Attacked, not broken

- Retry: Busy then Unknown gives attempts 2, marked, not retried again (green case).
- Mark on a non-unknown entry: outcome refusal (unit's case); kernel `store` Backend has no key
  (green case; no earlier case reads a known `store` rejection, so a mutant keying the mark on
  `kind == "store"` would have passed the unit's suite; I reasoned this from grep and did not run the mutant).
- Metrics: `spindle_bound_refusals_total` keeps 3 labels, `refusal="store"`, count 1 (both
  green cases); `series()` ignores `unknown`.
- Router vs listener vs console replay: all go through `Pending::serve`, one
  `RefusedBound::rejected` call (router.rs:411); a replay's own failed run is listed marked.
- JSON `null`: key inserted only when `unknown` (observe.rs:429); schema `$ref` enum `["unknown"]`,
  not nullable; UI `conform` refuses `null` ("not a string") and junk (`values`).
- Generated files: `slot task check:the_generated_types_have_no_drift` exit 0 at 080eca526.
- README:137-139, design § 11 row, CHANGELOG [Unreleased]: match the behaviour.
- UI vitest not run: no `node_modules` in the worktree, and installing them needs the network.

## 6. Written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path> (this report)

## 7. Findings block

```findings
- file: website/docs/concepts/observe.md
  line: 101
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: pre-existing
  message: the page says a refused bound command shows in GET /api/events by its absence alone, but a marked committed-unknown command whose commit landed has its event listed
- file: ess/domains/observe.yaml
  line: 934
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the committed field's summary says the entry's dead letter is marked the same, but an escalating binding (or a store that keeps none) leaves no dead letter
```
