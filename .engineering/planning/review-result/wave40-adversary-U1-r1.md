---
format: aep.planning-md/3
id: review-result:wave40-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 40 U1
relations:
- reviews: story:feed-turn-wait-under-long-hold
revision: 1
---
unit: wave 40 U1 story:feed-turn-wait-under-long-hold, unit head b3b3679d7; my cases at 5cd0cdf09 on adv/w40-u1
verdict: CONFIRMED (two suite gaps, one measurement; no red case, nothing holds the unit)
cases: executed 216→220, red 0
origin: introduced 2 / pre-existing 0 / undecided 1
wrote-outside-worktree: 9 paths, all under the assigned scratch directory
needs-coordinator: none

## 1. Diff stat (b3b3679d7..5cd0cdf09)

```
 .../spindle-kernel/adversary_w40_u1_postgres.rs    | 297 +++++++++++++++++++++
 crates/spindle-kernel/tests/spindle-kernel/main.rs |   2 +
 2 files changed, 299 insertions(+)
```

Both are test files. No implementation file was touched.

## 2. Cases added

File: `crates/spindle-kernel/tests/spindle-kernel/adversary_w40_u1_postgres.rs`. It is registered in
`tests/spindle-kernel/main.rs` under `#[cfg(feature = "postgres")]` and selected by the lane filter
`test(~postgres::)`. Each case drives the public `Reading` handle against the lane's server.

| Case | Asserts | Now |
|---|---|---|
| `every_other_read_answers_at_once_beside_a_held_back_read_on_postgres` | pool 1; an older transaction held 2.5 s; `events_after` held back. A `scan`, a `counts` and an `events_id` together answer in under 1 s while the held read still waits. The held read then answers 1 event. | green, 2.6 s |
| `held_back_reads_sharing_one_turn_are_each_given_up_at_stop_on_postgres` | pool 1; 6 held-back reads (`events_after_unless_stopped`, `events_head_unless_stopped`, `events_placed_after_unless_stopped`); stop set at 800 ms, past the 300 ms bound. Each returns given up within 500 ms of the stop. | green, 4.1 s |
| `many_held_back_reads_on_two_turns_all_answer_on_postgres` | pool 3 (2 turns); 8 held-back `events_after`/`events_head`. A scan beside them answers in under 700 ms, and all 8 then answer. | green, 3.7 s |
| `a_write_landing_during_a_held_back_read_holds_no_read_beside_it_on_postgres` | pool 2; a second commit lands 400 ms into a held-back read (D3 and the scoper's note). A scan answers in under 700 ms, and the read answers the write it waited for. | green, 2.4 s |

First run of the cases alone (`slot --timeout 30m --tokens 4 sh scripts/postgres-lane.sh lane -- env -u NEXTEST_TEST_THREADS cargo nextest run --locked --profile postgres -p spindle-kernel --test spindle-kernel --run-ignored all -E 'test(~adversary_w40_u1_postgres::)'`), exit 100:

```
FAIL [   0.569s] (1/4) ... every_other_read_answers_at_once_beside_a_held_back_read_on_postgres
panicked at crates/spindle-kernel/tests/spindle-kernel/adversary_w40_u1_postgres.rs:138:5:
assertion `left != right` failed: the log holds an event
  left: 0
 right: 0
PASS [   2.150s] (2/4) ... a_write_landing_during_a_held_back_read_holds_no_read_beside_it_on_postgres
PASS [   4.069s] (3/4) ... held_back_reads_sharing_one_turn_are_each_given_up_at_stop_on_postgres
PASS [   4.117s] (4/4) ... many_held_back_reads_on_two_turns_all_answer_on_postgres
Summary [   4.119s] 4 tests run: 3 passed, 1 failed, 622 skipped
```

That red came from my own wrong assumption, so it is not a finding. `events_id` reads the feed's first
event without waiting for the feed, so it answers 0 while the feed withholds the only event. Its
callers read it only after a read that waited (`spindle-cli/src/egress.rs:414-418`,
`spindle-host/src/host/reader.rs:256-257`). I removed that assertion and the case now only checks
that the id answers.

The second run added an uncommitted probe, `probe_a_scan_waits_behind_a_feed_read_blocked_on_the_publication_gate_on_postgres`.
The case file with the probe is kept in scratch as `with-probe.rs`. The probe holds eventlog's shared
publication gate (`pg_advisory_xact_lock_shared` on `[prefix,"publication"]`) for 3 s from a
connection of its own. It starts a reading-handle `events_after`, then a `scan` 300 ms later.
Output:

```
PROBE feed read 2.000573792s Err(Busy("event store deadline exceeded during database statement or lock")); scan in line 1.707516347s Ok(1)
the scan waited 1.707516347s for the turn of a feed read blocked on the publication gate
Summary [  13.828s] 5 tests run: 4 passed, 1 failed, 622 skipped
```

I removed the probe before the commit. It is finding 3.

## 3. Suite run (after the cases existed, probe removed)

`slot --timeout 30m --tokens 4 task check:postgres`, exit 0:

```
Starting 220 tests across 3 binaries (1616 tests skipped)
PASS [   2.421s] (106/220) ... adversary_w40_u1_postgres::a_write_landing_during_a_held_back_read_holds_no_read_beside_it_on_postgres
PASS [   2.643s] (111/220) ... adversary_w40_u1_postgres::every_other_read_answers_at_once_beside_a_held_back_read_on_postgres
PASS [   4.068s] (117/220) ... adversary_w40_u1_postgres::held_back_reads_sharing_one_turn_are_each_given_up_at_stop_on_postgres
PASS [   3.728s] (120/220) ... adversary_w40_u1_postgres::many_held_back_reads_on_two_turns_all_answer_on_postgres
Summary [  66.109s] 220 tests run: 220 passed, 1616 skipped
within: 67.374 s of 100 s
each-test-within: 220 tests, the slowest 11.893 s, each within 15 s
```

Before: 216, from the implementor's reported lane count. After: 220.
`cargo clippy -p spindle-kernel --all-targets --locked -- -D warnings`: exit 0. `cargo fmt -- --check`: clean.

## 4. Findings (tree: adv/w40-u1 at 5cd0cdf09; implementation at b3b3679d7)

1. `crates/spindle-kernel/src/sqlite.rs:1891`: mutant the suite misses. CONFIRMED, origin introduced, note.
   - What was measured: the turn that `placed_after` takes for the read after the wait
     (`let Some(_turn) = turns.take_unless(stop)?`) is checked by no test. The turn-counting stub cases
     (`withholding_reading` callers, `sqlite.rs` tests at about :4313, :4352, :4420) drive only
     `events_head`, which runs `feed_end_on`. `events_after`, `events_placed_after` and
     `events_after_unless_stopped` all run `placed_after`, and no test counts turns on that path. If
     that line is dropped, the pool-1 handle runs a read beside the writer's connection on no turn,
     and no test fails. The lane cannot see it either: the pool waits instead of failing.
   - What reaches it: every PostgreSQL events read of the reading handle (egress, `/api/events`).
   - Fix to name: one more stub case, `events_after` on `withholding_reading`, that asserts
     `in_use == Some(1)` for every `Question::Feed`.

2. `crates/spindle-kernel/src/sqlite.rs:1322`: mutant the suite misses. CONFIRMED, origin introduced, note.
   - What was measured: `published_on` passes `stop` to each question's `take_unless`. No test has a
     stopped read waiting in line for a question's turn. If `stop` there is replaced by `None`, a
     stopped read waits up to `TURN_WAIT` instead of the 20 ms `STOP_LOOK`, and the suite stays green.
     My stop lane case passes either way, because question turns are free within milliseconds.
   - What reaches it: SIGTERM while a held-back read's question waits behind a long holder of the
     turn. Finding 3 shows such a holder exists, but only for about 2 s.
   - Fix to name: a stub case that holds the only turn, calls `events_head_unless_stopped`, sets stop
     at 100 ms, and asserts `Ok(None)` within 200 ms.

3. `crates/spindle-kernel/src/sqlite.rs:1891` and `:1984`: a read still waits for a slot behind a slow
   statement. INFEASIBLE, origin undecided, note.
   - What was measured (uncommitted probe, section 2): eventlog's `read_feed` takes the exclusive
     publication gate. While a publisher of the same prefix holds the shared gate, a feed read on its
     turn blocks: it failed `Busy` after 2.0 s, and a `scan` in line waited 1.707 s for its turn. This
     answers the brief's question: such a read still exists. It is bounded by eventlog's deadline
     (about 2 s here, `transaction_timeout` 10 s at most), far under `TURN_WAIT` 30 s, so no read in
     line fails.
   - The claim in b3b3679d7's doc comment still holds as worded: the blocked statement does not look
     at stop, so it holds the exit itself.
   - What reaches it: an append of the same component in flight for seconds. I found none beyond the
     writer's own short appends, hence INFEASIBLE.
   - Origin: reading the base with `git show 7e738665e:crates/spindle-kernel/src/sqlite.rs`, the same
     feed read also ran on a turn there. I did not run the probe at the base, so the origin stays
     undecided.

## 5. Attacked, not broken

- D3: a write landing between the feed wait and the read's turn. The read after the wait never calls
  `published` again (`placed_after`/`feed_end_on` read on one turn). The lane case is green.
- Stop inside a question's turn: the question finishes, then the stop check gives the read up. Six
  stopped readers on one turn all left within 0.5 s on the lane.
- Starvation: `Turns` is FIFO, and each question rejoins at the back and holds the turn for one
  statement. Eight readers on two turns plus a scan: the scan answered under 0.7 s.
- Turn count with pool > 1: questions and the final read never nest turns, so there is no
  self-deadlock with a cap of 1. Pool 3 case green.
- Error texts: the turn-wait text `a read waited {wait:?} for one of the {cap} reads ...` is
  unchanged. A turn error inside the wait propagates as is. The `held_back` error is still wrapped
  "was not answered".
- Rewritten `adversary_w32_u3` case: it can still fail. The 200-within-500 ms assertion fails if any
  read holds its turn across the feed wait. The new 503 assertion fails if the events read is not
  given up.
- `published` fast path and `!WITHHOLDS` take no turn. `current()` is in memory and uses no pool
  connection.
- `events_id` answers 0 while the feed withholds the first event (from my first run). Its callers
  read it only after a waited read, so this is not a defect.

## 6. Paths written outside the worktree

All under `<local path>`:

- `u1/cases-alone.log`
- `u1/cases-alone-2.log`
- `u1/suite.log`
- `u1/clippy.log`
- `u1/committed-version.rs`
- `u1/with-probe.rs`
- `u1/commit-msg.txt`
- `U1-r1.md` (this report)
- `u1/` (the directory itself)

The worktree also gained the lane's throwaway cluster under `target/`. `postgres-lane.sh` created and
removed it ("the cluster ... is removed and its postmaster ... is not alive").

## 7. Findings block

```findings
- file: crates/spindle-kernel/src/sqlite.rs
  line: 1891
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the turn placed_after takes for the read after the feed wait is counted by no test, since the turn-counting stub cases drive only events_head, so dropping it leaves the suite green
- file: crates/spindle-kernel/src/sqlite.rs
  line: 1322
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: no test has a stopped read waiting in line for a question's turn, so passing None instead of stop to published_on's take_unless leaves the suite green
- file: crates/spindle-kernel/src/sqlite.rs
  line: 1891
  category: concurrency
  severity: note
  verdict: INFEASIBLE
  origin: undecided
  message: a feed read blocked on eventlog's exclusive publication gate holds its turn until eventlog's deadline (probe 2.0 s; a scan in line waited 1.7 s), bounded far under TURN_WAIT and reached only by a long append of the same component
```
