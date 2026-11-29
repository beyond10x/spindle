---
format: aep.planning-md/3
id: story:small-view-writer-test-within-lane-bound
kind: story
status: draft
title: The small-view writer test stays inside the PostgreSQL lane's per-test bound
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/postgres.rs
revision: 2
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

- The PostgreSQL case's time has a cap under the lane's bound that does not depend on the
  runner's speed: the blocks stop at a deadline (at most 8 s) or after their count, whichever is
  first, and the comparison uses the blocks that ran, with at least a named minimum of commands in
  each mode.
- The memory-store case (`adversary_reading_a_small_view_does_not_make_each_write_copy_the_whole_store`)
  keeps its verdict and stays under 60 s.
- With the read made to copy the store on each write (a mutant of the reading handle), both cases
  still fail.
- The PostgreSQL lane passes 10 runs in a row through the pool, the test under 10 s in each.
