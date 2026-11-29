---
format: aep.planning-md/3
id: story:small-view-writer-test-within-lane-bound
kind: story
status: implemented
title: The small-view writer test stays inside the PostgreSQL lane's per-test bound
relations:
- serves: vision:spindle
- depends_on: story:feed-turn-wait-under-long-hold
scope:
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/postgres.rs
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T04:50:16Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T04:50:16Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T07:29:42Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
## Outcome

`spindle-host` `postgres::reading_a_small_view_does_not_make_the_writer_pay` stays inside the
PostgreSQL lane's 15 s per-test bound on CI's runner, with the same verdict: a writer that pays
for a read beside it still fails the test.

## Why

The release 0.33.0 pull request's PostgreSQL job failed with 215 of 215 tests passed, because
this test took 15.736 s against the lane's bound of 15 s (`scripts/each-test-within.sh 15`). The
same test took 4.2 s in wave 39's local lane, 3.5 s in wave 38's and 5.0 s on wave 39's pull
request. The lane's whole run took 82.2 s on that job against about 54 s on the others.

The test (`small_view_not_paid_for(host(4), 500)`, `adversary_concurrent_reads.rs:338`) runs a fixed
number of blocks of commands (`joins`, `:249`; `BLOCKS * 2` blocks of `BLOCK` commands with a
`SWITCH` pause between blocks). On PostgreSQL each command is a round trip, so its time scales
with the runner's load and has no cap of its own.

## Acceptance

- `reading_a_small_view_does_not_make_the_writer_pay` (`crates/spindle-host/tests/spindle-host/postgres.rs:123`,
  the PostgreSQL lane) has one deadline of 8 s from its start that covers the reset of its loans
  and the blocks of commands. The reset holds 200 loans, not 500. The blocks stop at the deadline
  or after their count, whichever comes first, and the comparison uses the blocks that ran. The
  case runs under 10 s on a loaded runner, inside the lane's 15 s bound.
- Each mode needs at least 10 commands (`MIN_COMMANDS`, two blocks of `BLOCK` = 5). With fewer in
  either mode the case fails, and its message names both counts and the deadline. It does not
  skip.
- `the_blocks_stop_at_their_deadline` (`crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs`,
  memory store, not ignored): `joins` runs with a submit that sleeps 200 ms per command through the
  new seam (D2) and a deadline of 2 s. It returns within the deadline plus one block (5 commands
  and one `SWITCH`), and with fewer than `BLOCKS * 2` blocks. It fails before the change, which has
  no deadline: the 80 commands take 16 s. It runs under 4 s.
- `too_few_commands_fail_naming_the_counts` (same file, not ignored): `assert_not_paid_for`, which
  now also takes the deadline the blocks ran under, gets 3 idle and 7 reading times and a deadline
  of 8 s, and panics. The panic message holds "3 idle", "7 reading", the value of `MIN_COMMANDS`
  and "8s". It runs under 1 s.
- The memory-store cases keep their verdicts and stay under 60 s:
  `adversary_reading_a_small_view_does_not_make_each_write_copy_the_whole_store` (`:331`) and
  `adversary_reading_the_events_does_not_make_each_command_copy_every_event_published` (`:351`).
- Shown once, then reverted, not a test: with the read made to copy the store on each write (a
  mutant of the reading handle), the PostgreSQL case and the memory case of `:331` both fail.
- Measurement, not a test, taken at the wave gate on `wave/40` with U1 merged (D4): a script
  without the `slot` prefix runs `slot --timeout 30m --tokens 4 task check:postgres` 10 times in a
  row. The report gives the pass count (the bar is 10 of 10) and this case's slowest time (the
  bar is under 10 s).

## Decided when scoped

The coordinator took each option on 2026-11-29, after critic round 1.

- D1 A: one deadline covers the whole PostgreSQL case, reset and blocks, and the reset holds 200
  loans. At about 3.3 ms a loan (`postgres.rs:95-101`) the reset takes under 1 s, and the blocks
  get the rest of the 8 s. Rejected B: a cap on the blocks alone, because the reset of 500 loans
  is not capped and can itself push the case past 15 s on a loaded runner.
- D2 A: `joins` takes the deadline and the submit function as parameters, so a test can slow each
  command without a change to `Host`. The three callers pass `submit` and a deadline: 8 s for
  PostgreSQL, 30 s for the memory cases.
- D3 A: fewer than `MIN_COMMANDS` in either mode fails the case and names both counts. Rejected:
  a skip, because a skipped case on a loaded runner would pass a writer that pays for the read.
- D4 A: this story is built after `story:feed-turn-wait-under-long-hold` (U1) merges, its worktree
  cut from `wave/40` with U1 in. The PostgreSQL case reads through `Reader::list`
  (`crates/spindle-host/src/host/reader.rs:327`) and the kernel's PostgreSQL `SharedReading`
  (`crates/spindle-kernel/src/postgres.rs:1459`), whose turns U1 rewrites. The 10-run measurement
  and the mutant run on the tree with U1 in.

## Scope

Derived 2026-11-29 by the coordinator at fbb72b910 after critic round 1. Every line is **cited**
(read from the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** the spindle-host test helper `joins` and its callers — cited
- **Files:** `crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs`: the constants
  `BLOCK`, `BLOCKS`, `SWITCH` (`:241-243`), `joins` (`:249-292`), `trimmed_mean` (`:304-310`),
  `assert_not_paid_for` (`:315-324`), the memory cases `:331-334` and `:351-370`,
  `small_view_not_paid_for` (`:338-346`) — cited
- **Files:** `crates/spindle-host/tests/spindle-host/postgres.rs:117-125`, the PostgreSQL case and
  its loan count — cited
- **Read path, not edited:** `Reader::list` (`crates/spindle-host/src/host/reader.rs:327`) through
  the kernel's PostgreSQL reading handle (`crates/spindle-kernel/src/postgres.rs:1459`), which U1
  rewrites — inferred
- **Documents:** none. A test change writes no CHANGELOG entry.
- **Would collide with:** no file of another wave 40 unit. It shares the reading handle with U1
  through the order in D4.

## Delivered

Wave 40, unit U6, merged into wave/40 at 9d9bfe85d (unit 164fff197, round 2 ad2556202, round 3 236c353ca, adversary 6630b3b76). Adversary round 1 found two red cases and two notes. Round 3 fixed all four.

Changed from the plan, during the wave:

- Each block runs one untimed command after its switch pause. Before that, the first timed idle command paid for the read that ended the previous block, so a writer paying 5x per read passed.
- Round 2 raised the reset to 500 loans so that the mutant was caught despite that leak. With 10 ms more per round trip, the 500-loan reset used up the whole 8 s deadline. Round 3 went back to 200 loans (`SMALL_VIEW_HELD`), the count the story names.
- At 200 loans the mutant (each write copies the store) fails 3 of 3, at 5.2x to 5.5x. The clean case passes 5 of 5 in 1.7 to 2.4 s.
- The adversary's two loaded-runner cases take about 8 s each in the PostgreSQL lane. That lane passed 222 cases in 57.5 s.
- The adversary's cases are in `adversary_concurrent_reads.rs` and `postgres.rs`, inside the planned scope.
