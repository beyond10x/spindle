---
format: aep.planning-md/3
id: story:feed-wait-under-load
kind: story
status: draft
title: The long-log head test passes in a loaded PostgreSQL lane
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: .config/nextest.toml
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/postgres.rs
- confidence: inferred
  path: crates/spindle-kernel/src/postgres.rs
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
- confidence: inferred
  path: scripts/gate-scripts.adversary-test.sh
revision: 4
---
## Outcome

`spindle-host postgres::the_head_reads_no_event_of_a_long_log` passes in the PostgreSQL lane, under
the lane's 15 s per-test limit, while the long-scan tests run beside it on the same database. A
PostgreSQL feed read no longer fails at a fixed 30 s: it keeps waiting while an older write
transaction is open, and fails at once, naming that transaction's absence, when none is.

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

- `a_feed_read_waits_while_an_older_write_transaction_is_open` (spindle-kernel, `sqlite.rs`
  `mod tests`, a stub log with `WITHHOLDS = true`): the read waits past its bound while the stub
  reports an older open transaction, and returns once it closes.
- `a_feed_read_fails_at_once_when_no_older_transaction_withholds` (same module): with no older
  transaction reported, a withheld position fails at once with an error that says so.
- `postgres::a_feed_read_outlasts_its_bound_while_an_older_transaction_runs` (spindle-kernel
  PostgreSQL tests, through `older_transaction`, `tests/spindle-kernel/postgres.rs:136`): with the
  bound set low, a read outlasts it while the older transaction runs and returns after it commits;
  under 15 s.
- `postgres::a_writer_reads_its_own_events_while_an_older_transaction_is_open` (`:171`) and
  `postgres::a_stopped_feed_read_returns_while_an_older_transaction_is_open` (`:232`) still pass.
- A case in `scripts/gate-scripts.adversary-test.sh` fails on a copy of `.config/nextest.toml`
  where the postgres profile does not run `postgres::the_head_reads_no_event_of_a_long_log` before
  the `postgres-heavy` group.
- `task check:postgres` passes 10 runs in a row with the test under the lane's 15 s per-test limit
  in each.
- The test still fails when the head reads an event of the long log: the `read == 0` assertions at
  `crates/spindle-host/tests/spindle-host/events_range.rs:1046,1056,1071` are unchanged.
- `CHANGELOG.md` `[Unreleased]` `### Fixed` says a PostgreSQL feed read waits while an older write
  transaction is open instead of failing after 30 s.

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
- **Tests:** `scripts/gate-scripts.adversary-test.sh:165` (already reads `.config/nextest.toml`) —
  inferred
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

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29.

- D1 the fix lands in the kernel and the lane: the kernel wait keeps waiting while an older write
  transaction is open and fails at once when none is; `.config/nextest.toml` runs the head test
  before the `postgres-heavy` scans.
- D2 acceptance 1 names the lane's 15 s per-test limit.
- D3 "the long-scan tests" are the ones the `postgres-heavy` filters name (`.config/nextest.toml:17`,
  `:22`).
- D4 acceptance 2 is covered by the existing `read == 0` assertions; nothing is added for it.
