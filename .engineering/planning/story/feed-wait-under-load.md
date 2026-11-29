---
format: aep.planning-md/3
id: story:feed-wait-under-load
kind: story
status: implemented
title: The long-log head test passes in a loaded PostgreSQL lane
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: .config/nextest.toml
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/postgres.rs
- confidence: inferred
  path: crates/spindle-kernel/src/postgres.rs
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_w39_u3_postgres.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
revision: 12
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T02:20:35Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T02:20:35Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T04:21:09Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

`spindle-host postgres::the_head_reads_no_event_of_a_long_log` passes in the PostgreSQL lane, under
the lane's 15 s per-test limit, while the long-scan tests run beside it on the same database, and
it no longer depends on the event feed publishing within a fixed 30 s. A PostgreSQL feed read whose
position an older transaction holds back keeps waiting past the 30 s bound, up to 120 s in all,
then fails; with no older transaction open the 30 s bound stays as today.

The two parts ship together, as one story and one unit: the lane order keeps the test under the
15 s limit, and the kernel wait removes the dependency on a fixed 30 s that the filed Outcome
names. Neither meets the Outcome alone.

## Why

Found during wave 31's U5 lane runs: on a fresh PostgreSQL 17.12 cluster the test failed at 32.1 s
with "the feed still withholds this store's write at position 10100 after 30s" while long-scan
tests held open transactions on the same server. It took 31.1 s on the base lane, 17.5 s and 1.2 s
in other lanes, and 0.74 s alone. Read at 9e4fdd80f: the bound is `PUBLISH_WAIT = 30 s`
(`crates/spindle-kernel/src/sqlite.rs:1267`), checked in `LogStore::published` (`:1243`, error text
`:1245`). Since the story was filed the long scans are shorter and run at most 3 at a time
(`.config/nextest.toml:11`, `postgres-heavy`), and the lane fails any test over 15 s
(`Taskfile.yml:211`, `scripts/each-test-within.sh`), so the 31.1 s and 17.5 s runs would now fail
even when the wait succeeds. In the postgres profile spindle-host runs at priority 10, after the
`postgres-heavy` scans at 30 and 20 (`.config/nextest.toml:17-28`), so the test's writes land after
the scans opened their transactions.

## Acceptance

Every error text below is the unit's wording; the tests check substrings: the position, the bound
waited (`30 s`, or `120 s` while an older transaction held the position back; in a test, the
bounds it set), and whether an older transaction held it back.

- `a_feed_read_waits_while_an_older_transaction_is_open` (spindle-kernel, `sqlite.rs` `mod tests`,
  a stub log with `WITHHOLDS = true`, the bounds set low): the read waits past its bound while the
  stub reports an older open transaction, and returns once it closes.
- `a_feed_read_fails_at_its_ceiling_while_an_older_transaction_stays_open` (same module): the read
  fails at the ceiling, and the error names the position, the ceiling and the older transaction.
- `a_feed_read_without_an_older_transaction_fails_at_its_bound` (same module): with no older
  transaction reported, the read fails at the bound as today, and the error names the position and
  the bound and says no older transaction held it back.
- `postgres::a_feed_read_outlasts_its_bound_while_an_older_transaction_runs` (spindle-kernel
  PostgreSQL tests, an older write transaction opened through `older_transaction`,
  `tests/spindle-kernel/postgres.rs:136`, the bound set low): the read outlasts the bound while the
  transaction runs and returns after it commits; under 15 s.
- `postgres::a_writer_reads_its_own_events_while_an_older_transaction_is_open` (`:171`) and
  `postgres::a_stopped_feed_read_returns_while_an_older_transaction_is_open` (`:232`) still pass.
- `.config/nextest.toml`'s postgres profile runs `postgres::the_head_reads_no_event_of_a_long_log`
  before the `postgres-heavy` group, and `task check:postgres` passes 10 runs in a row with that
  test under the lane's 15 s per-test limit in each.
- The test still fails when the head reads an event of the long log: the `read == 0` assertions at
  `crates/spindle-host/tests/spindle-host/events_range.rs:1049-1051`, `:1058-1060` and `:1074-1076`
  are unchanged.
- `CHANGELOG.md` `[Unreleased]` `### Fixed` says a PostgreSQL feed read keeps waiting, up to 120 s,
  while an older transaction holds its position back, instead of failing after 30 s.

## Scope

Derived 2026-11-29 by `story-scoper` at 9e4fdd80f. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-kernel`, the feed wait `LogStore::published` and its bound
  `PUBLISH_WAIT` — cited
- **Files:** `crates/spindle-kernel/src/sqlite.rs:1223` (`published`), `:1243` (bound check),
  `:1267` (`PUBLISH_WAIT = 30 s`) — cited
- **Files:** `crates/spindle-host/tests/spindle-host/postgres.rs:202`
  (`the_head_reads_no_event_of_a_long_log`) — cited
- **Also likely:** `.config/nextest.toml:27-28` (spindle-host's priority in the postgres profile) —
  inferred
- **Also likely:** `crates/spindle-kernel/src/postgres.rs:1396` (`Log for PostgresEventStore`,
  `WITHHOLDS = true`) and the trait at `sqlite.rs:179`, for the wait to ask the server about an
  older transaction — inferred
- **Also likely:** `crates/spindle-host/tests/spindle-host/events_range.rs:989` (the shared test
  body) — inferred, read only
- **Tests:** `crates/spindle-kernel/tests/spindle-kernel/postgres.rs:136`, `:171`, `:232` — inferred
- **Documents:** `CHANGELOG.md` `[Unreleased]` — inferred
- **Would collide with:** any unit touching spindle-kernel's PostgreSQL feed read (`sqlite.rs`
  1190-1270, the callers at 1655, 1672, 1748, 1757), or the PostgreSQL lane's scheduling
  (`.config/nextest.toml`, `Taskfile.yml:193` `check:postgres:run`)
- **Safety fact:** `PUBLISH_WAIT` is read only inside `LogStore::published` (`sqlite.rs:1243`,
  `:1246`), and `published` returns at once for SQLite (`WITHHOLDS = false`, `sqlite.rs:2301`,
  returned at `:1224`), so a change to the wait reaches only PostgreSQL feed reads: `placed`,
  `placed_after`, `feed_end` and `feed_end_unless`, including the reader stopped at exit
  (`story:leader-exits-promptly-on-sigterm`) — unproven
- **Open in the code:** whether the server withholds the feed for any older transaction or only an
  older write transaction (`postgres.rs:1385` says write, `:1395` says every); the unit settles it
  before it picks the query — inferred
- **Write or any transaction:** the unit settles from the server first which older transactions
  hold the feed back; the acceptance test opens an older write transaction, which both readings
  cover — cited

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29, revised after
the plan critics' round 1 where noted.

- D1 the fix lands in the kernel and the lane, in one unit: the kernel wait keeps waiting while an
  older transaction holds the position back, up to 120 s in all, and keeps the 30 s bound when none
  is open (revised: the "fails at once when none is" behaviour is dropped); `.config/nextest.toml`
  runs the head test before the `postgres-heavy` scans. No gate-script case guards the order
  (revised).
- D2 the lane acceptance names the lane's 15 s per-test limit.
- D3 "the long-scan tests" are the ones the `postgres-heavy` filters name (`.config/nextest.toml:17`,
  `:22`).
- D4 "the test still fails when the head reads an event" is covered by the existing `read == 0`
  assertions; nothing is added for it.

## Delivered

Wave 39, unit U3, merged into wave/39 at 398e1ff4c (unit 7ed6832e5, round 2 2b8aae61a, adversary ec218404c). Adversary round 1 found one blocker, two warnings and a note; round 2 fixed all four.

Changed from the plan, during the wave:

- The question whether an older write transaction holds the feed back is answered through the store's own pool: the store keeps the stream and version of its last committed write and reads that stream once after the bound. Round 1 asked through a connection of its own, which a hosted role at its connection limit refused (SQLSTATE 53300), and which broke the connection budget (components × pool + RESERVED). The `Server` connection and its 5 s statement limit are gone.
- A stopped read leaves before it asks; the next ask comes one bound after the last answer; each error names the limit and the time waited.
- Left for a backlog draft: the wait per turn (`TURN_WAIT`) is still 30 s.
