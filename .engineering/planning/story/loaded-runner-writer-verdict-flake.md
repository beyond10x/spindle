---
format: aep.planning-md/3
id: story:loaded-runner-writer-verdict-flake
kind: story
status: draft
title: The loaded-runner writer case of the PostgreSQL job passes every CI run
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

`spindle-host` `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay` passes every CI run of the PostgreSQL job. It failed once, on PR 145 run 46382346285 attempt 1 (2026-11-30): within the 8 s of `SMALL_VIEW_WITHIN` it reached 5 idle and 5 reading commands and needs 10. It passed on the re-run and in every local gate of waves 51 and 52 (228 tests of the PostgreSQL lane, slowest 12.2 s).

## Acceptance

- The case decides its verdict from a count the runner's load does not move: the number of commands it measures is fixed, and the deadline bounds the whole case rather than the count of blocks it reaches.
- 20 runs of the PostgreSQL job on CI pass the case; the case stays under 60 s.
- The bound of the comparison (4 times plus 2 ms) and `LOADED` are unchanged.

## Scope

- `crates/spindle-host/tests/spindle-host/postgres.rs`: `small_view_not_paid_for`, `SMALL_VIEW_WITHIN`, the case at `adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay`.
