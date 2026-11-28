---
format: aep.planning-md/3
id: story:paused-leader-answer-steady
kind: story
status: implemented
title: The paused-leader lane test answers 503 on every run
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: inferred
  path: crates/spindle-cli/src/database.rs
- confidence: inferred
  path: crates/spindle-cli/src/serve.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
- confidence: cited
  path: website/docs/concepts/capabilities.md
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-28T21:52:48Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-28T23:50:43Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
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

- The cause is named with `file:line`, in the unit's commit body and in this story's `## Notes`:
  where the leader maps an ended write session to `500` or `503`, and which order of events gives
  `500`.
- Before the change there is a red state that does not depend on chance: either a test that forces
  that order (for example the leader resumes and sees the write's error before it finds the lease
  lost) and is answered `500` on every run, or, where the order cannot be forced, the failure count
  of the unchanged test over N runs alone through the pool, above 0, with N recorded.
- After the change the forcing test, if there is one, is answered `503` on every run, and the
  test of the Outcome fails 0 times in 30 runs alone through the pool.
- The test keeps `assert_eq!(status, 503)`; no assertion is widened to accept `500`.
- The idle-timeout path also answers `503`: the check is
  `postgres::replicas::a_leader_paused_inside_a_write_is_taken_over_whole_within_the_lease_and_the_idle_timeout`,
  unchanged, green on the lane.
- The test ends within 15 s on the lane (the lane's per-test check) and within 6 s locally; the lane
  stays within its 100 s bound; no bound, timeout, thread count or shard is changed and no test is
  ignored.

## Scope

- `crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs` (cited): the test at line 1654 and its
  helpers.
- The leader's answer for a fenced or unconfirmed write (inferred): `crates/spindle-cli/src/database.rs`
  (`Kept::confirmed`, `Kept::fenced`, lines 1138-1170) and `crates/spindle-cli/src/serve.rs` (the
  `serve_with_unless` call that answers `503` with `LEASE_LOST`, lines 811-820); `CHANGELOG.md` under
  `Fixed` only if product behaviour changes.
- Not touched: `crates/spindle-cli/src/cli.rs` and `website/docs/reference/cli.md`, which U2 of
  wave 36 changes. If a help line in `cli.rs` turns out to need a change, it lands after U2 as a
  follow-up.

## Notes

Filed and taken into wave 36 on 2026-11-28 as a test-budget fix under the host operator's standing
rule (budget fixes first). The diagnosis started before the wave was activated, on
`unit/w36-paused-answer` forked from `main` at b45ba333.

## Delivered

Wave 36, unit U3, merged into wave/36 at 014978fa (unit f6ea758c, adversary 207147d7); adversary round 1 confirmed the change with three kept cases that kill a fresh-key, an unleased-resend and a pass-the-error mutant.

Changed from the plan, by the coordinator during the wave:

- The cause is in the product, not the test: a leader whose write session the server ended between the write's last statement and its `COMMIT` sent the `COMMIT` on resume; eventlog reports that as an unknown commit, answered 500. The fix lands in `crates/spindle-kernel/src/sqlite.rs` (`LogStore::grouped`), not in `spindle-cli` as scoped: a leased write with an unknown outcome is sent once more with the same idempotency key.
- The idle-timeout path has the same window; `postgres::replicas::a_leader_paused_inside_a_write_is_taken_over_whole_within_the_lease_and_the_idle_timeout` keeps asserting 503 on it, unchanged.
- The CI test failed 2 of 30 runs before, 0 of 30 after; two kernel cases with a proxy that holds the `COMMIT` were red before and green after (1.6 to 2.8 s).
- Adversary note, not reached: a leased write can spend a second 10 s transaction deadline on the resend; the reached cases end within about 12 s, `store_wait`.
