---
format: aep.planning-md/3
id: story:concurrent-reads-deadline-case-steady
kind: story
status: implemented
title: The concurrent-reads deadline case checks when each block started, not the run's total time
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/postgres.rs
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T11:35:43Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "proposed", to: "active", at: "2026-11-29T11:35:43Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "active", to: "implemented", at: "2026-11-29T14:11:32Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":6}}}
---
## Outcome

`adversary_concurrent_reads::the_blocks_stop_at_their_deadline`
(`crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs:428`) checks that the blocks
of commands stop at their deadline by recording when each block started, not by a wall-clock bound
on the whole run that a loaded runner can miss. The change is in that test file only; no product
crate changes.

## Why

On main's CI run 46255950922 (the merge of release 0.36.0, e031173c7), job macOS failed:
`the blocks took 3.788140167s under a deadline of 2s: more than the deadline and one block (1.2s,
with 500ms of margin)`. The bound is 3.7 s; the case passed on spindle#128's runs. A failed macOS
job on main stops `release.yml` at "Gate green on the tagged commit", so this case held release
0.36.0 (release run 46256217892 published nothing until the rerun). It is the day's second timing
failure after the QEMU pair case (`story:qemu-pair-reply-acknowledged`). The case was added in
`164fff197` for wave 40's `story:small-view-writer-test-within-lane-bound` and revised in `6630b3b76`,
`236c353ca` and `691820989`.

The bound `within + block + margin` (`:439-445`) adds the time of the case's own `SLOW` sleeps
(200 ms each, `:415`) and the thread switches to the deadline; on a loaded runner those overshoot,
and the case fails while the deadline did stop the blocks.

## Decisions

- D1: `joins` (`:266`, test code) records the instant each block's first command begins, and its
  break after the switch wait (`:320`) also stops when the deadline has passed, so no block begins
  after the deadline even when the switch wait ran past it. The recorded start is the one clock
  reading that the `:320` test compared with the deadline, taken once. The case asserts that every recorded
  start is before the deadline, that at least one block ran, and that fewer than `BLOCKS * 2` (16)
  blocks ran, as it does today
  (`:446-452`). The assertion on the total time (`:439-445`) is removed.
- D2: the other callers of `joins` (`:409`, `:567`, `:611`, and through `small_view_not_paid_for`
  the PostgreSQL cases at `postgres.rs:132` and `:382`) ignore the recorded starts and keep their
  assertions; with D1 they drop at most a block whose switch was taken after their deadline, which
  `joins` already documents.
- D3: the case keeps its deadline of 2 s and its `SLOW` steps; nothing in `crates/spindle-host/src`
  changes.

## Acceptance

- `adversary_concurrent_reads::the_blocks_stop_at_their_deadline` asserts on the recorded block
  starts (D1) and no longer on the total time; its failure message names each block that began at
  or after the deadline with its start.
- A mutant of `joins` that moves the deadline one block later
  (`deadline + SLOW * (BLOCK + 1)` at `:311`, `:317` and `:320`) fails the case, shown red. The
  run of the same mutant against today's total-time bound is reported beside it (three blocks end
  at about 3.6 s against its 3.7 s).
- Under load on this host (8 copies of the case at once, pinned to one core with `taskset -c 0`),
  the unchanged case fails at least once in 20 runs (the copies are raised from 8 until it does,
  and the count used is recorded), and the changed case passes
  50 of 50 runs under the same load, each within 60 s.
- The macOS job of the wave's pull request runs the case green.
- The other callers of `joins` (D2) pass unchanged, the PostgreSQL ones on the PostgreSQL lane.
- The unit touches only `adversary_concurrent_reads.rs` and `CHANGELOG.md` (`### Fixed`).

## Delivered

Wave 43, unit U3, merged into wave/43 at 9772c60f4 (unit 38ede6518, adversary merge of d9cf2bf9f). The adversary broke nothing; its case catches four mutants of `joins` the unit's own case passed.

Changed from the plan, during the wave:

- The unchanged case failed under load only at 128 pinned copies (1 of 20 rounds; 0 of 20 at 8, 16, 32 and 64); the changed case passed 50 of 50 rounds at 128 copies, slowest copy 7.6 s.
- The one-block-later mutant passes the old total-time bound 5 of 5 (3.61 s against 3.7 s) and fails the new check 3 of 3.
- The adversary's case `adversary_w43_u3_no_block_begins_after_a_switch_taken_past_the_deadline` observes each command through the Submit function, so the check no longer rests only on the starts `joins` records.
