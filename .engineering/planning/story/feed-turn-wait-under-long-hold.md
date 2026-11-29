---
format: aep.planning-md/3
id: story:feed-turn-wait-under-long-hold
kind: story
status: implemented
title: A feed read waiting for its turn outlasts a read held back up to the ceiling
relations:
- serves: vision:spindle
- depends_on: story:kernel-single-backend-features-build
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w32_u3.rs
- confidence: inferred
  path: crates/spindle-kernel/src/postgres.rs
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_w40_u1_postgres.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: inferred
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
revision: 12
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T04:50:14Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T04:50:14Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T07:29:37Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
## Outcome

A PostgreSQL read of the reading handle that waits in line for a turn does not fail at the 30 s
wait per turn (`TURN_WAIT`, `crates/spindle-kernel/src/sqlite.rs:1552`) while the read ahead of
it waits for the feed. A read holds no turn while the feed wait (`LogStore::published`) sleeps.
Each question to the database inside the wait takes a turn of its own, and the read after the
wait takes one. `TURN_WAIT` stays 30 s.

## Why

Found by wave 39's U3 implementor and adversary. U3 let a feed read wait up to the 120 s ceiling
while an older write transaction holds the feed back. All five feed reads of the reading handle
take their turn before that wait and keep it to the end (`sqlite.rs:1452`, `:1485`, `:1520`,
`:1531`, `:1538`). The handle allows the pool size minus 1 reads at once, at least 1
(`postgres.rs:1458-1461`). So every read, scan or position check queued behind a held-back read
fails at 30 s. With a pool of 1, one held-back read blocks every other read of the handle for up
to 120 s.

## Acceptance

- `a_read_in_line_outlasts_its_turn_wait_while_the_read_ahead_is_held_back` (`sqlite.rs`
  `mod tests`, `#[cfg(feature = "postgres")]`, the `Withholding` stub): a reading handle with one
  turn, a turn wait of 100 ms, a feed bound of 50 ms and a ceiling of 3 s. The first
  `events_head` is held back for 500 ms. A second `events_head` starts while the first holds the
  turn. Both answer the position. It fails before the change: the second read fails at 100 ms
  ("a read waited 100ms for one of the 1 reads"). It runs under 2 s.
- `each_question_inside_the_feed_wait_takes_a_turn_of_its_own` (same module): one turn, a feed
  bound of 50 ms, and the first `events_head` held back for 500 ms. The `Withholding` stub records,
  for each question the wait asks (`answers`, `held_back`), how many turns were in use while it
  ran: 1 for every question. A second reader's `events_head` starts 100 ms into the wait. Its own
  questions appear in the stub's `asked` record (`sqlite.rs:3718`), with the reader that asked,
  before the stub releases the write at 500 ms, between two questions of the first read. Which read
  returns first is not checked, because both wait for the same release. A change that asks without
  a turn fails the first half. A change that holds the turn across the wait fails the second, since
  the second reader then asks nothing before 500 ms. The stub gains the reading handle it needs
  (its `reading()` returns `None` today, `sqlite.rs:3975`). It runs under 2 s.
- `a_read_whose_turn_never_comes_fails_at_its_turn_wait` (same module): a test holds the only
  turn and does not give it back. A feed read in line fails within its turn wait, at most the
  ceiling. Its error holds "waited" and the turn wait that was set. It runs under 2 s.
- `a_held_back_read_leaves_the_reading_handle_to_other_reads_on_postgres`
  (`crates/spindle-kernel/tests/spindle-kernel/postgres.rs`, the PostgreSQL lane): a store with
  `pool = 1` and `feed_wait(300 ms, 10 s)`, and an older transaction held 1.5 s by
  `older_transaction`. Two reads of the reading handle (`events_after(0, MAX)`) both return
  `apart.match.Opened`. It runs under 15 s, the lane's limit per test. It guards against a
  regression and may pass before the change.
- These keep passing: the 4 tests of `mod turns` (`sqlite.rs:4178-4263`), the 5 `Withholding`
  tests (`:4024-4175`), `tests/spindle-kernel/postgres.rs:171`, `:232`, `:298` and `:327`, and
  `adversary_w39_u3_postgres.rs:179`.
- The one-backend gate of `story:kernel-single-backend-features-build` (U4, merged first) passes
  on this unit's head: `cargo clippy -p spindle-kernel --no-default-features --features sqlite
  --all-targets --locked -- -D warnings` and the same with `--features postgres` both exit 0.

## Decided when scoped

The coordinator took each option on 2026-11-29; D1, D2 and D5 were sharpened after critic round 1.

- D1 A: a read holds no turn while the feed wait sleeps. `published` takes the reading handle's
  `Turns` as an optional parameter and takes one short turn for each question it asks (`answers`,
  `held_back`). The read after the wait takes its own turn. `Turns` exists only with the
  `postgres` feature (`sqlite.rs:1555-1561`), and `published` sits in an impl built with either
  backend (`:1306`). So the parameter, or a wrapper that takes the turns, is gated on `postgres`,
  and the `sqlite`-only build keeps the signature it has today. Rejected B: a turn wait that
  follows the feed wait (ceiling plus bound, 150 s by default), because a scan queued behind a
  held-back read would then wait up to 150 s.
- D2 A: the turn wait gets a test seam first, with no change of behaviour. A `#[cfg(test)]`
  constructor of `SharedReading` takes the wait. It is gated on the same features as the tests
  that call it (`mod tests` is `all(test, feature = "sqlite")`, `:3142`, and the tests are also
  `postgres`-only), so neither one-backend build warns about an unused constructor. Then the first
  test goes red, then the fix.
- D3 A: the read after the wait reads at the `committed` position the wait answered. A write that
  lands between the wait and the read's turn does not start a new wait while the turn is held.
- D4 A: the `PUBLISH_WAIT` doc (`sqlite.rs:1385-1391`), which says it equals `TURN_WAIT`, is
  reworded to say what each wait bounds.
- D5 A: this story is built after `story:kernel-single-backend-features-build` (U4) merges, its
  worktree cut from `wave/40` with U4 in. Both edit `sqlite.rs`, and U4 adds the one-backend
  clippy gate this unit's code must pass.

## Scope

Derived 2026-11-29 by `story-scoper` at 96bde3947. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-kernel/src/sqlite.rs`, the reading handle `SharedReading`
  and its `Turns` — cited
- **Files:** `sqlite.rs:1552` (`TURN_WAIT`), `:1432-1435` (`SharedReading::new` sets it),
  `:1615-1651` (`Turns::take_unless`, its deadline and error text) — cited
- **Files:** the feed wait `LogStore::published` (`sqlite.rs:1306-1368`) and the five feed reads
  that hold a turn across it: `placed_unless` `:1452`, `events_after` `:1485`,
  `events_after_unless_stopped` `:1520`, `events_head` `:1531`, `events_head_unless_stopped`
  `:1538` — cited
- **Files:** `sqlite.rs:1385-1391`, the `PUBLISH_WAIT` doc — cited
- **Tests:** `sqlite.rs` `mod tests`, the `Withholding` stub (`:3712`, `withholding_asked` `:3991`)
  — cited
- **Tests:** `crates/spindle-kernel/tests/spindle-kernel/postgres.rs`, a lane test beside `:298`
  that uses `older_transaction` (`:136`) — inferred
- **Also likely:** `crates/spindle-kernel/src/postgres.rs:1451-1463`, the `Log::reading` doc —
  inferred
- **Documents:** `CHANGELOG.md` `[Unreleased]` `### Fixed` — inferred
- **Would collide with:** U4 `story:kernel-single-backend-features-build`, which edits
  `sqlite.rs:45` and `:152-154` only. No other unit of wave 40 edits spindle-kernel.
- **Safety fact:** only `SharedReading::new` reads `TURN_WAIT` (`sqlite.rs:1435`), and only
  PostgreSQL's `Log::reading` builds a `SharedReading` (`postgres.rs:1459`). SQLite reads take no
  turn. So the change reaches only the PostgreSQL reading handle, its scans included
  (`sqlite.rs:1468`, `:1473`, `:1723`, `:1740`, `:1753`). Unproven.
- Not established: whether two threads can `block_on` the stub store's single-thread runtime
  (`sqlite.rs:408`) at once without a stall.

## Delivered

Wave 40, unit U1, merged into wave/40 at ac4306698 (unit a6025e857 and b3b3679d7, adversary 5cd0cdf09), round 3 at 2ba4ba7b9 (unit 19284e17c). The adversary found no red case; its two mutant notes were closed in round 3 with two stub cases in `sqlite.rs` `mod tests`, each red with its mutant.

Changed from the plan, during the wave:

- `TURN_WAIT` stays 30 s. It now bounds only a wait for a turn, and each holder keeps its turn for one statement. Each question inside the feed wait (answers, held_back) takes one short turn, and the read after the wait takes its own.
- `published_on` (PostgreSQL only) takes the turns. The sqlite-only `published` keeps its signature.
- `adversary_w32_u3`'s view-read case relied on the removed wait. It was renamed `a_view_read_beside_an_events_read_held_in_the_feed_answers_and_the_exit_is_not_held` and checks a 503 at SIGTERM.
- Merged after U4 and U5, which share only `CHANGELOG.md` with it.
