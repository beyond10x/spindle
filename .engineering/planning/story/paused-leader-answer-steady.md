---
format: aep.planning-md/3
id: story:paused-leader-answer-steady
kind: story
status: draft
title: The paused-leader lane test answers 503 on every run
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs
revision: 3
---
## Outcome

`adversary_w31_u6::postgres::a_leader_paused_inside_a_write_answers_that_command_503_and_lands_nothing`
gives the same verdict on every run of the PostgreSQL lane: the command the paused leader was writing
is answered `503` and is not held. When the cause is in the product, a leader whose write session the
server ends while its lease is lost answers that command `503` on every run, on both the
`pg_terminate_backend` path and the `idle_in_transaction_session_timeout` path.

## Why

On 2026-11-28 the PostgreSQL lane of PR 115 (run 46190502065, attempt 1) failed on that test:

```
the command f1 the paused leader was writing: answers [("f1", 500)]; held ["t1"]; old leader exited Some(1)
left: 500  right: 503
```

The rerun of the same commit passed, and the release of 0.30.0 waited on that rerun. The test passed
on PR 113's CI and locally. Its last change (`story:postgres-lane-margin-ci`) ends the paused write's
session with `pg_terminate_backend` (SQLSTATE 57P01) in place of waiting 10 s for the store's
`idle_in_transaction_session_timeout` (SQLSTATE 25P03), so the answer may depend on which of the two
errors, or which of two events (the lost lease, the ended session), the leader sees first.

## Acceptance

- The cause is named with `file:line`: where the leader maps an ended write session to `500` or
  `503`, and whether the answer depends on an order of events.
- If the product answers `500` for a command whose write session the server ended after its lease
  was lost, it answers `503` after the change, and a test that ran red before the change shows it.
- The test keeps `assert_eq!(status, 503)`; no assertion is widened to accept `500`.
- Run alone 30 times through the pool, the test fails 0 times after the change; the count before the
  change is recorded.
- The test ends within 15 s on the lane (the lane's per-test check) and within 6 s locally; the lane
  stays within its 100 s bound; no bound, timeout, thread count or shard is changed and no test is
  ignored.

## Scope

- `crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs` (cited): the test at line 1654 and its
  helpers.
- The leader's answer for a write whose session ended (inferred): in `crates/spindle-host` or
  `crates/spindle-kernel`, and `CHANGELOG.md` under `Fixed` only if product behaviour changes.

## Notes

Filed and taken into wave 36 on 2026-11-28 as a test-budget fix under the host operator's standing
rule (budget fixes first). The diagnosis started before the wave was activated, on
`unit/w36-paused-answer` forked from `main` at b45ba333.
