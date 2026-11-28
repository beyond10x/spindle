---
format: aep.planning-md/3
id: review-result:wave36-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 36 U3
relations:
- reviews: story:paused-leader-answer-steady
revision: 1
---
unit: story:paused-leader-answer-steady; head f6ea758c6 plus your commit 207147d73
verdict: CONFIRMED
cases: executed 208→211, red 0
origin: introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory: <local path>
needs-coordinator: none

1. Diff stat (f6ea758c6..207147d73), test files only:
 crates/spindle-kernel/tests/spindle-kernel/adversary_w36_u3.rs | 361 +++ (new; child module of postgres)
 crates/spindle-kernel/tests/spindle-kernel/postgres.rs          |   3 +  (`#[path] mod adversary_w36_u3;` only)

2. Cases (postgres::adversary_w36_u3::*), run alone on the lane (scratch cases-alone.log). All green on the head:
- a_leased_write_that_landed_but_whose_answer_was_lost_is_answered_landed_once: COMMIT reaches the server, the proxy withholds the answer and cuts the client; B takes the lease. Expects Ok, version 1, one append group. PASS 2.7 s.
- a_leased_write_whose_resend_cannot_settle_its_outcome_stays_unknown: COMMIT dropped, client cut, server session stays open holding the key for 4 s. Expects StoreError::Unknown, nothing landed. PASS 6.4 s (over 5 s: 2 s lock wait of the resend plus a 4 s hold).
- an_unleased_write_whose_session_ended_before_its_commit_stays_unknown: no lease, the unit's Proxy plus end_the_write. Expects Unknown (no resend), nothing landed. PASS 1.4 s.
First run: compile error (missing `Store` import). Fixed; not a finding.
Mutant probe on a scratch copy (mutant.patch: resend under a fresh idempotency key, resend unleased writes too, pass the resend's own error on), local PostgreSQL 17 container, each test by itself:
  landed_once FAILED: Err(Backend("fenced: ... taken by another process (token 2 ...)"))
  cannot_settle FAILED: Err(Busy("event store deadline exceeded during database statement or lock"))
  unleased FAILED: Ok(())
  unit's ..._once_the_lease_was_taken_is_fenced ok; unit's ..._under_a_held_lease_lands_once ok
So the unit's suite stays green under that mutant. These three cases now cover it.

3. Suite: `slot --timeout 30m --tokens 4 task check:postgres` → "211 tests run: 211 passed", 53.3 s, "each-test-within: 211 tests, the slowest 12.054 s, each within 15 s", exit 0.

4. Judgement:
- crates/spindle-kernel/src/postgres.rs:101 (store_wait: "the longest one operation ... waits"), website/docs/concepts/environment-and-admission.md:681 ("operations keep their own 10 s deadline"), relied on by crates/spindle-cli/src/database.rs:881 ("each at most store_wait"). A leased write now has up to two transaction deadlines: one for the first attempt, then a new one for the resend (sqlite.rs:493). When the first session still holds the key, the resend ends after lock_timeout 2 s, so the total stays at about 12 s, the store_wait value. More than that needs a COMMIT that ran past 10 s and then finished, followed by a slow resend. I found nothing that reaches it. INFEASIBLE, introduced, note.

5. Attacked, not broken:
- Double landing: same group, same key. lock_identity is taken before the record is read, under READ COMMITTED. The dedup path (Bound) runs no fence.
- Resend's UnknownCommit: no loop; it stays unknown.
- Lease lost between the check and the write: the fence holds the lease row FOR UPDATE.
- Hang: the resend's lock wait is bound by lock_timeout 2 s.
- Unleased and SQLite path: unchanged.
- Wave-35 Unknown consumers: only see fewer Unknowns, each resolved to the truth.

6. Outside the worktree, all under <local path> cases-alone.log, cases-alone.try1-compile-error.log, lane.log, mutant-build.log, mutant.log, mutant.patch, commit-msg.txt, U3-r1.md. Already removed: the mutant clone mut/ (with a 902 MB target) and the container adv-w36-u3-pg (stopped, --rm).

```findings
- file: crates/spindle-kernel/src/postgres.rs
  line: 101
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a leased write whose commit is unknown now spends a second transaction deadline on the resend, so store_wait and the docs' "own 10 s deadline" no longer bound one operation, though no reached case exceeds about 12 s
```
