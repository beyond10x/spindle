---
format: aep.planning-md/3
id: review-result:wave59-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 59 U2
relations:
- reviews: story:loaded-runner-writer-verdict-flake
revision: 1
---
unit: wave 59 U2, story:loaded-runner-writer-verdict-flake; findings cover 247a702e; cases committed as 83c19836 on adv/w59-flake
verdict: CONFIRMED (warning): the one-group pre-write hides a writer that pays per write landed; the base's reset shape catches it
cases: executed 233→236 in the lane (before: the implementor's lane run, `postgres.txt`), 12→13 for the spindle-host filter outside the lane; red 0 on 247a702e, red under mutants as listed below
origin: introduced 2 / pre-existing 1 / undecided 0
wrote-outside-worktree: 16 files, all under the assigned scratch directory (part 6)
needs-coordinator: whether to keep `with_2000_loans_held_a_writer_does_not_pay_for_a_read` in the lane, since it adds about 1.8 s of lane time; the case is my suggestion and does not have to stay

Commit 83c19836. Do not push, merge or rebase it.

## 1. Diff (247a702e..83c19836)

```
 .../tests/spindle-host/adversary_w59_u2.rs         | 277 +++++++++++++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
 2 files changed, 279 insertions(+)
```

Both files are test files.

I broke the role file's rule against editing code under attack, because the brief told me to. I applied mutants to `crates/spindle-kernel/src/sqlite.rs` in my own worktree, one at a time, and reverted each with `git apply -R`. The role file says to mutate a copy instead. None of these mutants is in the commit, and `git status` was clean apart from my two test files before I committed.

## 2. Cases added (`crates/spindle-host/tests/spindle-host/adversary_w59_u2.rs`)

Count: 4 cases.
- 1 is not ignored, so it adds 1 to the workspace step's run count.
- 3 are ignored outside the lane. Their names contain `postgres::`, so the lane selects them: +3 lane tests and +3 to `test.workspace.skipped`.

| case | line | asserts | on 247a702e | red when |
|---|---|---|---|---|
| `a_measurement_of_a_store_holding_no_loans_fails_before_any_block` | 64 | `held_small_view_not_paid_for` on an empty memory host fails at the check before the deadline, saying "counts 0 loans and lists 0", within 1 s | green, 0.009 s | the check before the deadline is removed |
| `postgres::loans_held_before_the_host_opens_read_as_a_reset_leaves_them` | 237 | a host whose store already holds the group and a host reset to the same 200 loans show the same counts, loans listed, members, `Join` report, counts and lists after the `Join`, and published events | green, 0.53 s alone, 5.72 s in the parallel lane | the two setups diverge on anything listed |
| `postgres::after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read` | 261 | the shared measurement on a host that `reset_to` 200 loans outside the deadline (the base's shape) | green, 0.60 s alone, 2.17 s in lane | history mutant M3, copy mutant M1 |
| `postgres::with_2000_loans_held_a_writer_does_not_pay_for_a_read` | 274 | the shared measurement with 2,000 loans written as one group | green, 0.72 to 1.26 s alone, 1.76 s in lane (idle 2.1 to 2.9 ms, reading 2.7 to 3.7 ms) | scan mutant M2 |

These cases are guards. Their red output comes from the mutants, run on 247a702e, with the case alone or with the existing guard beside it.

M3 is the history mutant. While a read holds its turn, each `commit_all` reads the stream of the Loan entity one event at a time. Patch: `adv2/mutant-history.patch`. The first run of `after_a_reset...`, verbatim:
```
thread 'adversary_w59_u2::postgres::after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read' (1253307) panicked at crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs:401:5:
joining a member beside a read of the members, with 200 loans held: a command takes 69.622275ms (trimmed mean of 40) while a thread reads beside the host, 3.385551ms while the same thread reads nothing: the writer pays for the read
        FAIL [   4.241s] (1/2) spindle-host::spindle-host adversary_w59_u2::postgres::after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read
```

M2 is the implementor's `mutant-scan.patch`. The first run of `with_2000...`, verbatim:
```
joining a member beside a read of the members, with 2000 loans held: a command takes 32.590463ms (trimmed mean of 40) while a thread reads beside the host, 1.945981ms while the same thread reads nothing: the writer pays for the read
        FAIL [   2.409s] (1/1) spindle-host::spindle-host adversary_w59_u2::postgres::with_2000_loans_held_a_writer_does_not_pay_for_a_read
```

### Mutant results on 247a702e (reading/idle trimmed means)

The comparison's bound is 4 times the idle mean plus 2 ms.

| mutant | `postgres::reading_a_small_view_does_not_make_the_writer_pay` (guard) | `after_a_reset...` (mine) | `with_2000...` (mine) | base guard body* | loaded case |
|---|---|---|---|---|---|
| M3 history (mine) | **green 3/3**: 1.40x, 1.44x, 1.62x | red 3/3: 20.6x, 19.4x, 29.5x | green 3/3 | red 3/3: 19.7x, 19.0x, 16.2x | not run |
| M1 copy (implementor's `mutant-copy.patch`) | red 2/2: 47.7x, 45.1x | red 2/2: 48.1x, 45.5x | not run | not run | run 1 red (124.8 vs 26.5 ms at 13 ms); run 2 green (3.7x at 13 ms, 2.2x at 26 ms, blocks 8.06 s of 8 s, case 14.51 s) |
| M2 scan (implementor's `mutant-scan.patch`) | **green 3/3**: 4.15x, 4.14x, 4.00x | **green 3/3**: 3.98x, 3.99x, 3.96x | red 3/3: 16.7x, 16.96x, 16.95x | not run | not run |

\* The base guard body is `small_view_not_paid_for(host(4), 200, 8 s)`, exactly the body of the case at 3f2f1d45 (`git show 3f2f1d45:.../postgres.rs:131-133`). I ran it as a probe at HEAD, where that helper is unchanged.

The loaded case is not required to fail M1 (story Acceptance). Under M1 it still ran within 14.51 s.

Outputs:
- `adv2/mutant-history.txt`
- `adv2/mutant-history-base-guard.txt`
- `adv2/mutant-copy.txt`
- `adv2/mutant-scan.txt`
- `adv2/mutant-scan-2000.txt`

## 3. Suite runs, after the cases existed, with all mutants reverted

`slot --timeout 30m --tokens 4 task check:postgres` exited 0:
```
     Summary [  57.193s] 236 tests run: 236 passed, 1939 skipped
within: 61.676 s of 100 s: ...
each-test-within: 236 tests, the slowest 11.527 s, each within 15 s
kpi: 0 violations; job postgres, lanes test: 1 held, 0 figures compared
        PASS [   8.330s] ( 88/236) ... postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay
        PASS [   0.981s] ( 48/236) ... postgres::reading_a_small_view_does_not_make_the_writer_pay
```

Lane cases over 5 s that I added: `loans_held_before_the_host_opens_read_as_a_reset_leaves_them` took 5.72 s in the parallel lane. Its reset of 200 loans makes about 400 calls one after another.

Outside the lane, `cargo nextest run --locked -p spindle-host --test spindle-host -E 'test(~adversary_w59_u2::) or test(~adversary_concurrent_reads::)'` exited 0: `13 tests run: 13 passed, 357 skipped`. The longest was `the_blocks_stop_at_their_deadline` at 2.52 s.

`cargo clippy -p spindle-host --tests --locked -- -D warnings` exited 0.

Logs: `adv2/suite-postgres.txt`, `adv2/suite-workspace.txt`, `adv2/clippy.txt`.

## 4. Findings

**F1: CONFIRMED, introduced, warning (mutant).** `crates/spindle-host/tests/spindle-host/postgres.rs:157`
- **What changed:** the guard now measures on loans written as one append group. Each write lands with one `spindle.written` event on the Loan entity's stream. So after the group that stream holds 1 event; after a reset it holds 200.
- **What was measured:** a writer whose cost while a read runs grows with the writes landed, not with the rows (M3), passes the changed guard 3/3. The base guard's body fails it 3/3, as does my `after_a_reset...` case.
- **What reaches it:** no such code was found in a product crate; I built the mutant. It narrows the story's claim "A writer that pays still fails" to writers whose cost grows with the rows.
- **Status:** my committed case `after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read` closes the gap.

**F2: CONFIRMED, pre-existing, note (mutant).** `crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs:379` (`SLOWER` 4 plus `SLACK` 2 ms)
- **What was measured:** a writer that scans every loan once after each read (M2) passes at 200 loans, at 3.96x to 4.15x. That holds for the guard, for the reset shape, and on 3f2f1d45 (3.7x to 4.1x, the implementor's `u2/mutant-scan-base-means.txt`).
- **What reaches it:** a constructed mutant. The bound is out of this story's scope.
- **Status:** the one-group setup makes 2,000 loans cheap to hold (the case ran 0.72 to 1.76 s). At 2,000 loans M2 fails 3/3 at about 17x. My case `with_2000_loans_held_a_writer_does_not_pay_for_a_read` holds that.

**F3: CONFIRMED, introduced, note (judgement).** `crates/spindle-host/tests/spindle-host/postgres.rs:62` and `:362`
- **The claim:** the doc comments, and the story's D1 ("one transaction, not floored, whatever the runner's load"; "takes 400 round trips out of the case"), present the group as costing nothing that grows with load.
- **What the code does:** `LogStore::commit_all` on PostgreSQL first reads each new instance's stream version with its own query (`crates/spindle-kernel/src/sqlite.rs:579-614`, `standing` → `stands_at` → `last` → `stream_version`, one `SELECT MAX(version)` each). So writing 200 loans makes at least 200 queries one after another before the append.
- **What was measured:** the group took 40 to 54 ms with no CPU load and 214 to 260 ms with 16 busy threads on the lane's 4 CPUs (`adv2/probes.txt`).
- **Effect:** none on the verdict, because the group is written outside the deadline. It adds to the test's wall time against the lane's 15 s, twice in the loaded case.
- **Fix to name (not applied):** reword the two comments to say "one group, its rows' versions read one by one, outside the deadline".

## 5. What I attacked and could not break

- **Pre-written store vs. reset:** the counts, loans listed, members, `Join` report and published events are identical (the equivalence case is green). The only difference I found is the Loan entity stream's version: 1 after the group, 200 after a reset. Nothing the measurement reads uses it; F1 is where it matters.
- **Vacuous passes:**
  - A store holding 0 loans fails before any block (my case on line 64).
  - A mode switch the thread beside never takes, or a block cut short, fails the new check that each mode timed exactly 40 commands.
  - The memory case is unchanged: the only line removed from `adversary_concurrent_reads.rs` is a `use`, and `small_view_not_paid_for` is untouched.
- **Floor sweep:** 3 runs each, lane pinned to 4 CPUs. At floors of 36, 40, 42 and 44 ms every run counted 40 and 40. The blocks took 6.97 to 7.05 s, 7.74 to 7.78 s, 8.13 to 8.14 s and 8.50 to 8.53 s. The 42 and 44 ms runs still pass because a block that starts before the deadline runs to its end. So the count first flips above 44 ms, not at about 40 ms as D1 estimated. Between 13 and 40 ms the verdict did not move.
- **CPU contention:** 0, 4, 8 and 16 busy threads on 4 CPUs, 3 runs each. Every run counted 40 and 40. Reading/idle stayed between 0.84x and 1.71x (worst: 16.55 vs 9.70 ms); the bound is 4x plus 2 ms.
- **Per-test bounds:** in the lane, the loaded case took 8.33 s and the slowest test 11.53 s, against 15 s per test. The lane's parallel part took 61.7 s of its 100 s. Every test stayed under 60 s.
  - The loaded case's wall time is the two measurements added together. Above a store round trip of about 36 ms it would pass the 15 s per-test bound before its count check flips. I worked this out from the sweep times and did not run it.

## 6. Paths written outside the worktree

All under `<local path>`:
- `U2-r1.md` (this report)
- `commit-msg.txt`
- `run.sh`
- `probe.rs.txt` (the probe module, never committed)
- `adversary_w59_u2.rs.kept`
- `mutant-history.patch`
- `run1-cases.txt`
- `mutant-history.txt`
- `mutant-copy.txt`
- `mutant-scan.txt`
- `mutant-scan-2000.txt`
- `mutant-history-base-guard.txt`
- `probes.txt`
- `clippy.txt`
- `suite-postgres.txt`
- `suite-workspace.txt`

Inside the worktree, the lane removed its throwaway clusters under `target/`, and `target/adv-w59-u2/` was created and removed again.

## 7. Findings block

```findings
[
  {"file": "crates/spindle-host/tests/spindle-host/postgres.rs", "line": 157, "category": "mutant", "severity": "warning", "verdict": "CONFIRMED", "origin": "introduced", "message": "The guard now measures on loans written as one append group, so a writer whose cost while a read runs grows with the writes landed passes it 3/3 (1.4x to 1.6x), while the base guard's body fails it 3/3 (16x to 20x); the committed case after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read restores the coverage."},
  {"file": "crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs", "line": 379, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "pre-existing", "message": "A writer that scans every loan once after each read passes at 200 loans (3.96x to 4.15x, inside 4x plus 2 ms) here and on 3f2f1d45, and fails 3/3 at about 17x with 2,000 loans held in one group (case with_2000_loans_held_a_writer_does_not_pay_for_a_read)."},
  {"file": "crates/spindle-host/tests/spindle-host/postgres.rs", "line": 62, "category": "judgement", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "The docs of hold and loaded call the group one transaction and not floored as if it cost nothing that grows with load, but commit_all on PostgreSQL reads each new instance's stream version with its own query (200 one after another), measured at 40 ms with no load and up to 260 ms under CPU load; outside the deadline, so only the wall time is affected."}
]
```
