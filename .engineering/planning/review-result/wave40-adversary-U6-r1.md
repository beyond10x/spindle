---
format: aep.planning-md/3
id: review-result:wave40-adversary-U6-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 40 U6
relations:
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
unit: wave 40 U6 story:small-view-writer-test-within-lane-bound, unit head ad2556202; cases committed at 6630b3b76 on adv/w40-u6
verdict: NEEDS-CHANGE
cases: executed 288→290 (spindle-host binary, default profile) and 220→222 (task check:postgres), red 2
origin: introduced 3 / pre-existing 0 / undecided 1
wrote-outside-worktree: 2 (scratch dir <local path> and worktree spindle-w40-u6-adv-mutant)
needs-coordinator: the loan count: 500 loans fail a clean writer on a runner as loaded as 0.33.0's (F2), and 200 loans let the mutant pass because of the leak in F1; the fix in F1 makes 200 catch it. Story revision 8 still says 200 loans (F4).

## 1. Diff

```
$ git --no-pager diff ad2556202 --stat
 .../spindle-host/adversary_concurrent_reads.rs     |  91 +++++++++++++
 crates/spindle-host/tests/spindle-host/postgres.rs | 150 ++++++++++++++++++++-
 2 files changed, 240 insertions(+), 1 deletion(-)
```

Both are test files. The 1 deletion is the `use spindle_kernel::{...}` line, which now also imports `StoreError`. No implementation file was touched. A probe (`probe_w40_u6`) sat in these two files while I measured and was removed before the commit.

## 2. Cases added

Before writing the cases I took measurements, not suite runs: a timing probe printed every command time of the PostgreSQL case, 3 runs on the unit head and 3 runs with the implementor's `mutant.patch` applied in a separate worktree.

**A. `adversary_concurrent_reads::adversary_w40_u6_a_writer_paying_five_times_its_time_for_each_read_fails`** (adversary_concurrent_reads.rs:513, memory store, 3.7 s). The test passes a `paying` submit through the new `Submit` seam: a command takes 10 ms, or 50 ms when a read has run since the last command. The `read_noted` read sets that flag. This is the mechanism of the implementor's mutant, a read making the next write copy every entity. The case asserts that `assert_not_paid_for` fails for this writer. **Red now**, 4 runs of 4. Output of its first run alone:

```
FAIL [   3.683s] (1/1) spindle-host::spindle-host adversary_concurrent_reads::adversary_w40_u6_a_writer_paying_five_times_its_time_for_each_read_fails
panicked at crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs:532:5:
a writer whose commands beside a read take 50.408141ms against 10ms passed the comparison: 7 of the 40 idle commands paid for the read before their block
```

The line number is 534 after rustfmt.

**B. `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay`** (postgres.rs:376, PostgreSQL, 11.7 s alone, 13.3 s in the lane). It is the unit's own case with the same `small_view_not_paid_for(_, 500, SMALL_VIEW_WITHIN)`, but the PostgreSQL store is wrapped in `Loaded`, which adds 10 ms to each round trip. The writer is clean: no mutant. **Red now.** Output alone:

```
panicked at crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs:339:5:
joining a member beside a read of the members, with 500 loans held: 0 idle and 0 reading commands ran within the deadline of 8s, fewer than the 10 each mode needs to compare them
FAIL [  11.674s] (1/1) spindle-host::spindle-host postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay
```

Calibration of the 10 ms, from a probe that was not committed: under the same `Loaded` store, the old shape (500 loans, every block, no deadline) took 14.4 s, 11.5 s of it the reset. The 0.33.0 pull request measured 15.7 s for that shape, so 10 ms is a milder load than the runner that motivated the story.

**C. `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_with_200_loans`** (postgres.rs:385, 7.5 s alone, 8.0 s in the lane). The same load with the story's 200 loans. **Green.** It is the control: the deadline mechanism holds, and the 500 loans are what fails.

**D. `adversary_concurrent_reads::adversary_w40_u6_one_mode_short_of_the_minimum_fails_whatever_the_other_timed`** (adversary_concurrent_reads.rs:456, under 0.01 s). It checks three inputs: 9 idle with 40 reading fails naming both counts, 40 idle with 9 reading fails the same way, and 10 with 10 passes. **Green now.** It kills two mutants of the count check at :340 that `too_few_commands_fail_naming_the_counts` lets through, because that test gives both modes too few (3 and 7). Both mutants were run in the mutant worktree:

- With `&&` changed to `||`: D FAILS with "one mode a command short of the minimum, and the comparison passed", and `too_few_commands_fail_naming_the_counts` PASSES.
- With `>=` changed to `>`: D FAILS with "two blocks each: 10 idle and 10 reading commands ran within the deadline of 8s, fewer than the 10 ...", and `too_few_commands_fail_naming_the_counts` PASSES.

## 3. Suite runs (after the cases existed)

```
$ cargo nextest run --locked -p spindle-host --test spindle-host            # exit 100
FAIL [   3.686s] (288/290) ... adversary_w40_u6_a_writer_paying_five_times_its_time_for_each_read_fails
Summary [  10.187s] 290 tests run: 289 passed, 1 failed, 16 skipped
$ cargo nextest run --locked -p spindle-host --test spindle-host -E 'not test(~adversary_w40_u6)'   # exit 0, my two memory cases deselected
Summary [  10.067s] 288 tests run: 288 passed, 18 skipped
$ slot --timeout 30m --tokens 4 task check:postgres                          # exit 201
FAIL [  13.293s] (103/222) ... postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay
PASS [   8.027s] ( 74/222) ... postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_with_200_loans
PASS [   2.744s] ( 51/222) ... postgres::reading_a_small_view_does_not_make_the_writer_pay
Summary [  56.602s] 222 tests run: 221 passed, 1 failed, 1620 skipped
```

The lane's "before" count of 220 comes from the implementor's lane log (`smallview/r2-pg.log`), not from a run of mine. Over 5 s: B takes 11.7 to 13.3 s and C takes 7.5 to 8.0 s, both under the lane's 15 s bound.

## 4. Findings

**F1: each idle block's first command pays for the previous block's read.** Location: adversary_concurrent_reads.rs:287 (`joins`). Verdict NEEDS-CHANGE, origin undecided.
- **Measured:** case A is red. 7 of the 40 idle times are paid. The trim drops 4, so 3 stay in the idle mean and lift it from 10 to about 13.3 ms. A writer paying 5 times its own time then passes a bound of 4 times plus 2 ms.
- **What reaches it:** the reviewed mutant on PostgreSQL (`probe-mutant.log`):
  - At 500 loans each idle block's first command took 17 to 27 ms against about 2.5 ms, and the idle trimmed mean rose to 4.0 to 4.8 ms.
  - The mutant failed the full 16-block run at only 4.58x, 4.82x and 4.90x. In run 1 the reading mean was 19.30 ms against a limit of 18.85 ms, a margin of 2 %. The implementor's 5.6x was not reproduced here.
  - At 200 loans the mutant passes at 3.98x to 4.13x, 3 runs of 3. That is the cause of "with 200 the mutant passed by chance".
- **Fix tested, not applied:** one untimed command after each `SWITCH` (`fix-shape.patch`). With it in the mutant worktree:
  - case A turns green, and the existing memory cases stay green;
  - with 200 loans the PostgreSQL case fails the mutant at 5.4 to 5.5x, 3 runs of 3 (`fix-probe-pg-mutant200.log`), and passes the clean writer in 1.7 s, 2 runs of 2.
- **Origin:** the block loop is the same at base abfc0ebe0. The case needs the new `Submit` seam, so it could not run at base, and the origin stays undecided.

**F2: with 500 loans the reset takes the whole 8 s deadline on a loaded runner, and a clean writer fails.** Location: postgres.rs:130. Verdict NEEDS-CHANGE, origin introduced (ad2556202).
- **Measured:** case B is red with "0 idle and 0 reading commands"; case C, the same load at 200 loans, is green.
- Alone and unloaded, the reset of 500 loans took 0.93 to 1.21 s, about half of the case's time. It makes 1,000 of the case's roughly 1,160 round trips, because `Host::reset_to` loads and then commits each loan.
- The blocks are mostly `SWITCH` sleeps, about 0.96 s of their 1.2 s, and do not grow with load; the reset does. A clean writer fails once the reset plus 3 blocks pass 8 s, which takes about 6.7 ms of extra time per round trip. That load makes the old shape take about 10 s.
- **What reaches it:** the 0.33.0 pull request's runner took this case to 15.7 s. Inferred: the split between reset and blocks on that runner was not measured, and the case assumes the extra time is spread evenly over the round trips.
- **Effect:** on that runner the case would most likely still go red, only faster, which misses the story's Outcome ("with the same verdict").
- D1 itself rejected an uncapped 500-loan reset for this reason.

**F3: `too_few_commands_fail_naming_the_counts` cannot catch a wrong count check.** Location: adversary_concurrent_reads.rs:425. Verdict CONFIRMED, origin introduced.
- It passes with `||` and with `>` in the check at :340. Case D added; it kills both mutants.

**F4: the story and the code disagree on the loan count.** Location: story:small-view-writer-test-within-lane-bound, Acceptance and D1. Verdict CONFIRMED, origin introduced.
- Revision 8 says "The reset holds 200 loans, not 500"; ad2556202 holds 500. The commit says the coordinator records this change. It has not been recorded yet.

All findings cover adv/w40-u6 at 6630b3b76 (unit head ad2556202 plus my cases).

## 5. Attacked, not broken

- **Truncation helping a paying writer:** the opposite happens. With 2 blocks per mode the mutant shows 6.8 to 7.6x, because the trim removes the single paid idle command.
- **Unbalanced idle/reading counts:** an odd number of blocks gives idle one more block; the comparison is unaffected.
- **Warm-up in the first block:** idle block 0 shows none. The first reading command is about 3x (9 ms) and the trim drops it. Clean ratios stay between 0.96 and 1.55 at every truncation (`verdicts.sh` on `probe-clean.log`).
- **The minimum count:** fewer than 10 commands fails; it does not skip.
- **Flakiness of the unit's PostgreSQL case:** 4 of 4 passed alone in 2.2 to 2.3 s and once in the lane in 2.7 s; the 6 probe runs were clean.
- **The memory cases:** the memory cases (`:331`, `:351`) kept their verdicts. `the_blocks_stop_at_their_deadline` stays green at 2.5 s with the fix in F1.

## 6. Written outside the worktree

- `<local path>`, containing:
  - scripts: `probe.sh`, `pg-one.sh`, `pg-repeat.sh`, `verdicts.sh`
  - patch and commit message: `fix-shape.patch`, `commit-msg.txt`
  - logs: `probe-clean.log`, `probe-mutant.log`, `caseA.log`, `caseA-mutant-or.log`, `caseA-mutant-gt.log`, `caseC-red.log`, `caseC-control.log`, `fix-probe-memory.log`, `fix-probe-pg-mutant200.log`, `fix-probe-pg-clean200.log`, `suite-memory.log`, `suite-memory-before.log`, `suite-pg-summary.log`, `unit-case-repeat.log`
  - A copy of the tree, `mutant-tree/`, was made there and deleted; it could not reach PostgreSQL.
- `<local path>`: this report.
- `<local path>`:
  - a managed worktree made with `worktree create --base ad2556202 --seed-target`, detached;
  - it holds uncommitted test-only changes: the fix of F1 and 200 loans; `rows.rs` is back at the head;
  - its `target/` contains a build and the lane's throwaway clusters, which were removed by the lane script;
  - my lease on it is released. The coordinator owns its cleanup.

```findings
- file: crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs
  line: 287
  category: mutant
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: undecided
  message: the first timed command of each idle block pays for the read the reading block before it ended with, so 3 paid idle times survive the trim and a writer paying 5x per read passes, and the reviewed mutant passes at 200 loans and fails at 500 by 2 to 11 percent
- file: crates/spindle-host/tests/spindle-host/postgres.rs
  line: 130
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: with 500 loans the reset holds about 1000 of the case's 1160 round trips, so under 10 ms extra per round trip (milder than 0.33.0's runner) it takes the whole 8 s deadline and a writer that does not pay fails with 0 commands, where 200 loans pass
- file: crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs
  line: 425
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: too_few_commands_fail_naming_the_counts gives both modes too few, so it stays green with || for && or > for >= in the MIN_COMMANDS check
- file: story:small-view-writer-test-within-lane-bound
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the story at revision 8 requires a reset of 200 loans and the case holds 500
```
