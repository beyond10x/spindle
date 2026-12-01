---
format: aep.planning-md/3
id: review-result:wave56-u2-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
approve

Every round-1 finding is closed, and I found nothing new in the revised body. I checked each closing claim against the tree and the eventlog pin.

- **Foreign-table-lock case.** It is dropped, and the code supports the reason given.
  - eventlog maps SQLSTATE `55P03` to `Deadline` (`lib.rs:2513-2518`).
  - Spindle maps `Deadline` to `Busy` (`sqlite.rs:3257-3260`).
  - The session's `lock_timeout` is 2 s (`pool.rs:229`), so `t2` is refused at about 2 s.
  - The 11 s of that case is its own lock hold, so the premise I questioned is corrected (Why § 4, D4).
- **Range owned by the type.** D2 A now has `PostgresStore::open` refuse a bound outside 1 to 10 s, as `Lease::connect` does for its term (`postgres.rs:446-452`). A kernel case covers it, and the range is named a test knob. `open` at `postgres.rs:185-193` is the right place for the check, before `config`.
- **Consumers.** Why § 3 matches the code.
  - `store migrate` uses its own options (`postgres.rs:162-168`).
  - The state-move lock session clears its idle timeouts itself (`state_move.rs:419-420`).
  - `database()` feeds `run`, `run --component`, egress and `state move`.
  - The docs acceptance names each consumer that honours the setting and each that does not.
- **Relations.** The Relations line now carries `decomposes epic:kpi-ratchet`.
- **Pause search.** Its share and the remaining worst case are stated (Why § 2). D6 gives the default and the alternative, so a default proceeds. The body claims only the 7 s it removes, which no longer overstates the fix.

I found no new seam in the set. It is still one story with no cycle, chain or split abstraction. Its edges are `serves vision:spindle`, `decomposes epic:kpi-ratchet` and `informed_by story:postgres-lane-margin-ci`. The three new tests are each demonstrable alone, and the `test.workspace.tests` count of +3 matches them.

What I read: the revised body, with spot checks of the cited lines in `sqlite.rs`, `state_move.rs`, `postgres.rs`, `adversary_w31_u6.rs`, `kpi/baseline/test.json` and eventlog's `lib.rs`, plus the round-1 commands. Graph edges walked: the same 3, none outside the set.

What I could not establish:
- Whether U1's `45adb45ce` count move (2831 to 2846) is as stated. It is not in this tree, and the baseline here still reads 2831.
- That collision is the parallel-safety critic's, and the acceptance critic owns whether the CI-run lines are checkable. Neither sets my verdict.

```findings
[]
```
