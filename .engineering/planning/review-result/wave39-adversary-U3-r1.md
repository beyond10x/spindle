---
format: aep.planning-md/3
id: review-result:wave39-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 39 U3
relations:
- reviews: story:feed-wait-under-load
revision: 1
---
unit: story:feed-wait-under-load; head 7ed6832e5 plus your commit ec218404c (branch adv/w39-u3)
verdict: NEEDS-CHANGE
cases: executed 213→215, red 1
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: <local path> <local path>
needs-coordinator: whether F1 holds the unit (hosted roles at their admitted connection limit get the old 30 s failure, not a regression against base)

## 1. Diff (git --no-pager diff --stat 7ed6832e5 HEAD)

```
 .../spindle-kernel/adversary_w39_u3_postgres.rs    | 205 +++++++++++++++++++++
 crates/spindle-kernel/tests/spindle-kernel/main.rs |   2 +
 2 files changed, 207 insertions(+)
```
Test files only. No implementation file touched.

## 2. Cases added (crates/spindle-kernel/tests/spindle-kernel/adversary_w39_u3_postgres.rs)

- `adv_w39_u3_a_hosted_read_outlasts_its_bound_with_its_role_at_its_connection_limit`: a hosted store
  (TLS, CA, migrated by the owner) whose serving role has `CONNECTION LIMIT 1` with `database_pool 1`,
  sharing 1, the one limit the hosted open admits for that pool (1 to components x pool); feed_wait
  300 ms / 10 s; older write transaction held 1.5 s; asserts the read answers `["apart.match.Opened"]`.
  RED now. Run alone first (`slot --timeout 30m --tokens 4 sh scripts/postgres-lane.sh lane -- cargo
  nextest run --locked --profile postgres -p spindle-kernel --test spindle-kernel --run-ignored all
  -E 'test(~adversary_w39_u3_postgres::)'`), output verbatim:

```
FAIL [   1.691s] (2/2) spindle-kernel::spindle-kernel adversary_w39_u3_postgres::adv_w39_u3_a_hosted_read_outlasts_its_bound_with_its_role_at_its_connection_limit
assertion `left == right` failed: the read outlasts its 300 ms bound while the older transaction runs (it ran 372.992883ms)
  left: Err("store: the feed still withholds this store's write at position 3 after 0.3 s, and whether an older transaction held it back was not answered: store: the server was not asked whether an older transaction holds the feed back: store: PostgreSQL refused the connection: too many connections for role \"adv_w39_u3_r1795922712700028185\" (SQLSTATE 53300)")
 right: Ok(["apart.match.Opened"])
```

- `adv_w39_u3_a_reading_handle_outlasts_its_bound_while_an_older_transaction_runs`: reading handle made
  after feed_wait(300 ms, 10 s) outlasts its bound while an older write runs 1.5 s. GREEN (1.583 s).
  Guards `LogStore::shared` copying `server` and `wait` (sqlite.rs:464-465); no existing test reaches
  the reading handle's server question (the implementor's reading-handle tests use the 30 s default
  and a 1.5-2 s holder, so `held_back` never runs). Mutant not run (would need a scratch copy of the
  workspace and lane).

## 3. Suite run (after the cases existed)

`slot --timeout 30m --tokens 4 task check:postgres` -> exit 201
```
Starting 215 tests across 3 binaries (1596 tests skipped)
PASS [   2.944s] (  2/215) spindle-host::spindle-host postgres::the_head_reads_no_event_of_a_long_log
FAIL [   1.672s] (106/215) spindle-kernel::spindle-kernel adversary_w39_u3_postgres::adv_w39_u3_a_hosted_read_outlasts_its_bound_with_its_role_at_its_connection_limit
Summary [  54.386s] 215 tests run: 214 passed, 1 failed, 1596 skipped
task: Failed to run task "check:postgres:run": exit status 100
```
`<before>` 213 = 215 minus my 2 cases, both selected in this run (implementor's count was not given to me).
Slowest test 11.44 s (pre-existing spindle-cli case). Head test ran 2nd of 215, 2.9 s.

## 4. Findings

F1 NEEDS-CHANGE / introduced / blocker - crates/spindle-kernel/src/postgres.rs:1424
- measured: the case above; the server question opens a connection beyond the pool (`session`), the
  role at its limit refuses it (53300), the read fails at its bound while the older transaction runs.
- reaches it: hosted open requires the serving role's CONNECTION LIMIT in 1..components x
  database_pool (postgres.rs:69-70, :180); eventlog's pool keeps idle connections, so once a store's
  pool has grown to its size (writer + pool-1 concurrent reads: the loaded case this story is about)
  every server question is refused. Default pool 4, limit 4 reaches it under 4-way load; pool 1 at once.
- not a regression against base (base failed at 30 s too); the Outcome's wait does not happen there.
- fix to name: ask through a pool connection (the store's own pool, one statement), or budget the
  extra connection (role limit components x pool + 1, RESERVED) and say so.

F2 CONFIRMED / introduced / warning - crates/spindle-kernel/src/postgres.rs:1507 (and :69)
- doc says a store "opens no connection beyond its pool's database_pool" and the budget is
  components x pool + RESERVED; each read that waits its bound now opens one more, up to one per turn
  plus the writer (pool per store) at once. Doc and budget no longer true.

F3 CONFIRMED / introduced / warning - crates/spindle-kernel/src/sqlite.rs:1273
- doc promises a stopped reader leaves "within one pause ... and one ask"; at the deadline iteration
  the server question (connect_timeout 2 s + HELD_WAIT 5 s) runs before `stop` is looked at
  (sqlite.rs:1316 before :1335). Not made a case: a test file cannot slow the check.

F4 CONFIRMED / introduced / note - crates/spindle-kernel/src/sqlite.rs:1317
- `deadline = waited + bound` uses `waited` from before the ask (doc: "from that answer"); and the
  ceiling error names the ceiling while the read can run ceiling + one ask (<=7 s) + pause + feed read.

## 5. Attacked, not broken
- held_back predicate = eventlog's WATERMARK / first_unsettled (lib.rs:61, :2683) restricted to <= position; equivalent.
- commit between bound and check: Ok(false) re-reads the feed (sqlite.rs:1320) before failing.
- check connection leak: client dropped each ask; driver task ends; one connection per bound, not per loop.
- schema/prefix unquoted: schema passes validate_identifier, prefix from postgres_prefix; same as eventlog.
- SQLite: WITHHOLDS false returns before any wait (sqlite.rs:1282).
- nextest override: first match wins, head test priority 40, ran 2nd of 215, 2.9 s.
- feed_wait(b, b) or ceiling < bound: never asks, error says an older transaction held it back; the
  feed withholds only while one does, so the text is true in practice. Not raised.
- known gap (implementor): TURN_WAIT 30 s; a reading-handle turn can now be held 120 s. Not retested.

## 6. Paths written outside the worktree
<local path>
<local path>
<local path>
<local path>
The lane's cluster under the worktree's target/ was removed by the lane script.

## 7. Findings block

```findings
- file: crates/spindle-kernel/src/postgres.rs
  line: 1424
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the server question opens a connection beyond the store's pool, so a hosted serving role at its admitted connection limit refuses it (53300) and the feed read fails at its bound while an older write transaction runs
- file: crates/spindle-kernel/src/postgres.rs
  line: 1507
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the doc and the connection budget (components x pool + RESERVED, :69) say a store opens no connection beyond its pool, but each read that waits its bound now opens one
- file: crates/spindle-kernel/src/sqlite.rs
  line: 1273
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: a stopped reader is promised to leave within one pause and one feed ask, but the server question (up to 2 s connect plus 5 s statement) runs before stop is looked at
- file: crates/spindle-kernel/src/sqlite.rs
  line: 1317
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the next ask counts from before the previous ask rather than from its answer, and the ceiling error names the ceiling though the read can run one server ask past it
```
