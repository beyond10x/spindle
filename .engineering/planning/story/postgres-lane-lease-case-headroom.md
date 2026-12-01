---
format: aep.planning-md/3
id: story:postgres-lane-lease-case-headroom
kind: story
status: implemented
title: The PostgreSQL lane's paused-leader case runs the store's 10 s transaction bound at 3 s
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
- informed_by: story:postgres-lane-margin-ci
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/database.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w56_u2.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/postgres.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/postgres/replicas.rs
- confidence: cited
  path: crates/spindle-kernel/src/postgres.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/adversary_w56_u2.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/main.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel/postgres.rs
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: website/docs/concepts/environment-and-admission.md
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T13:22:26Z", actor: "human:operator", revision: 3, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-12-01T13:22:27Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-12-01T14:49:53Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

The PostgreSQL lane (`task check:postgres`) gets headroom under its 15 s per-test bound back.
The lane case that waits out a PostgreSQL store's transaction bound in real time runs that bound at
3 s instead of 10 s:

- `spindle-cli` `postgres::replicas::a_leader_paused_inside_a_write_is_taken_over_whole_within_the_lease_and_the_idle_timeout`.
  It took 10.705 to 13.007 s on 13 CI runs and 18.046 s on the run that failed.

The change removes 7 s from every run of the case. On runs like the 13 before, that leaves 3.7 to
6.0 s. The target is at most 7.5 s, half the bound, on this change's CI run. The case's pause
search is left as it is (D6), so a run whose search is slow can still take longer (Why § 2).

The bound becomes a value of the type that owns it, `spindle_kernel::Database`. That type refuses
a value outside 1 to 10 s, and `run` reads it from a new setting `database_transaction_timeout`,
the way it reads `database_lease`. The product default stays 10 s, and one fast case holds it. The
range is a test knob, not a tuning range. No `run` flag is added. The 15 s per-test bound, the
lane's 100 s bound, the lease of 2 s and every assertion of the case stay as they are.

Relations: `decomposes epic:kpi-ratchet`, `serves vision:spindle`, `informed_by
story:postgres-lane-margin-ci` (the story that put the 15 s bound on the lane). Every line
reference is read at 13b6ea739. eventlog references are to eventlog-postgres at the pinned rev
c3a8db5d (`crates/spindle-kernel/Cargo.toml:22-24`).

## Why

The workspace rule says a test near or over its budget is a defect, fixed before the next feature.
Raising a timeout, adding shards or waiting longer is not a fix.

Under the epic, this is a budget defect of the kind its D3 puts first
(`.engineering/planning/epic/kpi-ratchet.md:75`), among its test figures "the slowest test, the
PostgreSQL run's time" (`:41-42`). It was found by the lane's per-test check, not by a figure: the
PostgreSQL job holds no slowest-test figure. Its one figure, `test.postgres.run_ms` (baseline
69853 ms, band 35 %, so 45.4 to 94.3 s; `kpi/baseline/test.json:38-50`,
`ess/kpi/test.json:44-53`), stays inside its band. The change takes 7 s from one of 230 tests that
run on 8 threads, and the last two runs measured 54.9 and 58.6 s.

### 1. The failure

The PostgreSQL job of CI run 46648713164 (job 142646773271, the release pull request 154 at
610d56c10) failed in `scripts/each-test-within.sh 15` (`Taskfile.yml:283`):

```text
each-test-within: 18.046 s, over the bound of 15 s: spindle-cli::spindle-cli postgres::replicas::a_leader_paused_inside_a_write_is_taken_over_whole_within_the_lease_and_the_idle_timeout
each-test-within: 1 of 230 tests over 15 s
```

The parallel part took 58.627 s of its 100 s. On the 13 runs before, the case took 10.705 to
13.007 s: 46647795532 11.045, 46642656380 10.836, 46627430274 11.602, 46614723721 12.049,
46613795454 11.200, 46612080435 12.577, 46608982579 10.705, 46534549367 11.328, 46491089548 11.809,
46487103209 12.006, 46479854025 11.474, 46478308765 13.007, 46452698723 12.163. That is 71 to
87 % of the bound on an ordinary run.

### 2. What the case waits out, and who owns each bound

The case is at `crates/spindle-cli/tests/spindle-cli/postgres/replicas.rs:916-1036`. It starts a
leader and a standby on one schema with a lease of 2 s (`:31`, passed as `database_lease` by `run`
at `:221-233`). It fires commands at the leader and sends SIGSTOP until a pause lands inside a
write (`:960-975`). Then it waits up to `PAUSED_TAKEOVER` for the standby's "took the lease of
board" (`:914`, `:976-987`):

```rust
const PAUSED_TAKEOVER: Duration = Duration::from_millis(2_000 + 10_000 + 1_334);
```

| wait | value | owner |
|---|---|---|
| the store's idle timeout: the server ends the paused write's session, which holds the lease row locked | 10 s | eventlog sets `idle_in_transaction_session_timeout` on every pooled session from `PoolOptions::transaction_timeout` (`src/pool.rs:116-125`, default `:230`). Spindle builds the `PoolOptions` of every served store at `crates/spindle-kernel/src/postgres.rs:190-193`, from `Database` (`:53-72`), leaving `transaction_timeout` at that default |
| the lease running out after the pause | at most 2 s, inside the 10 s | `LEASE` (`replicas.rs:31`), validated from 1 s (`postgres.rs:446-452`) |
| one ask of the standby | at most 1.334 s | a third of the lease per ask, and the wait for the next (`postgres.rs:495-499`) |
| the pause search | 200 ms paused, one query and 20 ms resumed per try, up to 60 tries | the case itself (`replicas.rs:960-975`) |
| two process starts, the old leader's exit | a few hundred ms each | `Replica::start`, `exit_within(ANSWER)` (`replicas.rs:996`) |

The same `transaction_timeout` is also each store operation's client-side deadline (eventlog
`src/lib.rs:358-368`, `:385`).

The pause search's share:

- On the 13 runs, everything but the 10 s took 0.7 to 3.0 s, so the search took at most 3.0 s
  there.
- On the failed run, everything but the 10 s took 8.0 s. The split is not in the log: nextest
  prints no output of a passing test, so the case's own "took over … after the pause" line is not
  shown.
- Worst case by the code: a search that lands on its 60th try alone takes over 13 s. After the
  change, a passing run is bounded only at about 13 + 3 + 1.334 s plus the starts, roughly 18 s.
  Before the change it was about 25 s.
- So the change takes 7 s from every run and does not bound the search (D6).

Inferred, not proven: on the failed run, three other `spindle-cli` lane tests that started while
the case ran stretched by 8 to 12 s:

- `adversary_w32_u3::postgres::a_post_under_way_at_sigterm_is_saved_before_the_standby_takes_over`:
  14.923 s, against 4.928 s on 46647795532;
- `postgres::split_restart::an_unsent_event_is_delivered_after_restart_on_postgres`: 13.585 s;
- `postgres::an_egress_cursor_survives_on_postgres`: 12.804 s, against 1.758 s.

A paused write holds a transaction id. A store's feed answers an event only below the server-wide
`pg_snapshot_xmin` (`postgres.rs:1405-1416`), so while the leader is paused, the feed of every
store on the server waits, for up to the idle timeout. The cut shortens that hold by 7 s too.

Two derived values read the default and stay correct only while a store's bound is at most 10 s:

- `spindle_kernel::postgres_store_wait` (`postgres.rs:100-109`, acquisition 2 s plus transaction
  10 s), which bounds the lease thread's closing wait (`crates/spindle-cli/src/database.rs:914-927`);
- `PUBLISH_WAIT`, three times 10 s (`crates/spindle-kernel/src/sqlite.rs:1474-1481`).

### 3. Who reads the settings

`database()` (`crates/spindle-cli/src/database.rs:134-153`) is the one reader of the `database_*`
settings.

These consumers open stores through `PostgresStore::open` (`postgres.rs:185`), so they honour the
new bound:

- `run`'s stores (`stores`, `database.rs:182-185`);
- `run --component` (`component_stores`, `:196-205`);
- the egress lanes' second handle on a component's store (`crates/spindle-cli/src/egress.rs:190-192`,
  `:326-327`);
- `state move`'s target stores (`crates/spindle-cli/src/state.rs:82`; `StateTarget::open`,
  `crates/spindle-kernel/src/state_move.rs:221-224`).

These consumers keep their own waits and ignore it:

- `store migrate` (`database.rs:1249`), on its own 60 s `PoolOptions` (`postgres.rs:162-168`);
- the lease's own connection (`Leases::connect`, `database.rs:328-329`; `Lease::connect`,
  `postgres.rs:446-463`), whose statement and lock waits are a third of the lease
  (`postgres.rs:495-516`);
- `state move`'s lock session, which clears its idle timeouts itself (`state_move.rs:419-420`).

Admission (`components`, `database.rs:155-168`) reads no setting.

### 4. The other lane tests over 5 s on run 46647795532

Read from job 142643571939's log, escape codes stripped. The parallel part took 54.885 s, and the
slowest test 11.437 s.

| test | s | what it waits for | same mechanism |
|---|---|---|---|
| `adversary_w31_u6::postgres::a_write_behind_a_foreign_table_lock_fails_in_time_without_losing_the_lease` | 11.437 | its own lock, held 11 s and joined before any assertion (`adversary_w31_u6.rs:1949-1957`); see below | no |
| `postgres::replicas::a_leader_paused_inside_a_write_…` | 11.045 | the store's idle timeout (§ 2) | yes: the defect |
| `adversary_w31_u6::postgres::a_healthy_leader_posts_promptly_on_a_short_and_a_long_lease` | 9.503 | runs on a 1 s and a 10 s lease, each post awaited behind the feed (`:1205`) | no |
| `spindle-host` `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay` | 8.095 | an 8 s deadline of loaded round trips (`crates/spindle-host/tests/spindle-host/postgres.rs:451`) | no |
| `postgres::replicas::adversary_w33_u3::a_claim_that_outlasts_the_runs_wait_…` | 7.687 | trigger pauses past the lease connection's statement timeouts (`adversary_w33_u3.rs:753`) | no |
| `adversary_w31_u6::postgres::a_foreign_lock_on_the_lease_row_holds_up_the_takeover_and_the_leader_exits_1` | 7.135 | a foreign row lock held 6 s by a session no idle timeout of the store applies to (`:1838`) | no |
| `adversary_state_move::a_refused_move_leaves_every_table_of_the_schema_as_it_found_it` | 6.963 | the move's 5 s wait for a held schema (`crates/spindle-kernel/src/state_move.rs:369`) | no |
| `adversary_w31_u6::postgres::a_refused_standby_warns_once_and_says_when_it_is_back` | 6.855 | about 4 s of a standby's polls (`:1500`) | no |
| `state_move::a_move_holds_two_connections_of_the_serving_role_and_refuses_fewer` | 6.499 | the move's 5 s retry (`state_move.rs:378`) | no |
| `spindle-host` `postgres::a_reset_is_kept_across_a_restart` | 6.426 | no fixed wait named (inferred: work and feed reads) | no |
| `adversary_w31_u6::postgres::a_paused_leader_behind_a_foreign_row_lock_loses_its_lease` | 6.166 | a foreign row lock held 5 s (`:1892`) | no |
| `spindle-kernel` `postgres::adversary_w36_u3::a_leased_write_whose_resend_cannot_settle_its_outcome_stays_unknown` | 5.979 | a proxy stuck 4 s and the 2 s lock wait (`adversary_w36_u3.rs:295`) | no |
| `spindle-kernel` `postgres::a_dead_letter_survives_on_postgres` | 5.649 | no fixed wait named (inferred: work) | no |
| `postgres::replicas::adversary_w33_u3::a_put_back_that_outlasts_the_runs_wait_…` | 5.606 | trigger pauses of 0.5 s per row (`adversary_w33_u3.rs:896`) | no |
| `state_move::a_move_into_a_schema_another_move_holds_exits_1_naming_it_and_writes_nothing` | 5.565 | the move's 5 s wait | no |
| `postgres::replicas::adversary_w33_u3::a_reset_that_outlasts_the_lease_…` | 5.565 | trigger pauses under a 1 s lease (`:440`) | no |
| `spindle-kernel` `adversary_postgres_named::adv3_one_group_of_many_writes_lands_as_on_sqlite` | 5.508 | CPU and statements (`:751`) | no |
| `spindle-kernel` `adversary_postgres_named::adv3_drawn_command_sequences_scan_as_sqlite_does` | 5.189 | CPU and statements (`:350`) | no |
| `spindle-kernel` `state_move::a_second_move_into_a_held_schema_is_refused_after_a_short_wait` | 5.051 | the move's 5 s wait | no |
| `adversary_w31_u6::postgres::a_resumed_leader_posts_no_event_the_new_leader_committed` | 5.050 | the 2 s lease and its posts (`:382`) | no |

The foreign-table-lock case is not covered by the 10 s bound, read from the code and not run:

- Its comment says the lock is held past "the store's 10 s deadline" (`adversary_w31_u6.rs:1928-1936`).
- But the write that waits for board's events table meets the session's `lock_timeout` of 2 s
  first (eventlog `src/pool.rs:116-125`, `:229`). eventlog maps that SQLSTATE `55P03` to `Deadline`
  (`src/lib.rs:2513-2518`), Spindle maps `Deadline` to `StoreError::Busy`
  (`crates/spindle-kernel/src/sqlite.rs:3257-3260`), and no layer retries it. So `t2` is answered
  `503` about 2 s into the lock.
- In wave 31 the adversary saw a write behind a foreign lock on the lease row refused with this text, "event store deadline exceeded during
  database statement or lock" (`.engineering/planning/review-result/wave31-adversary-U6-r8.md:29`).
- The case lasts 11 s because it holds its lock 11 s and joins it before any assertion (`:1949-1957`).
- A hold just past 2 s would shorten it without this setting. That is a test-only change with a
  premise to correct, so it is left out of this story (D4).

The state move's own 5 s waits (`state_move.rs:369`, `:378`) are a bound of another owner. Four
tests wait them out (5.05 to 6.96 s), and they are not taken in here.

## Decisions

- D1 (default A): how the case runs the store's transaction bound short.
  - A (default): the bound becomes a value of `Database` (`postgres.rs:53-72`), the type that
    already carries the `database_*` settings into the store's `PoolOptions`.
    `PostgresStore::open` checks it and passes it as `transaction_timeout` at `:190-193`.
    `database()` reads it from the setting `database_transaction_timeout`
    (`SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT`), the way it reads `database_lease`
    (`database.rs:271-287`). Every consumer in Why § 3 that opens a store honours it, and the docs
    row says which do and which do not. The product default stays 10 s, eventlog's own. No flag is
    added, so `crates/spindle-cli/src/cli.rs` stays untouched. One fast case holds the default.
    This is the method of `story:test-step-headroom` D2 A.
  - B: the test ends the paused session itself (`pg_terminate_backend`), as
    `adversary_w31_u6::postgres::a_leader_paused_inside_a_write_answers_that_command_503_and_lands_nothing`
    already does (`adversary_w31_u6.rs:1678-1690`, 4.212 s on the failed run). The case would no
    longer test that the store's own idle timeout ends the paused write, which is the bound it names
    and the site documents (`website/docs/concepts/environment-and-admission.md:697-700`). The two
    cases would then be the same.
  - C: a shorter default in eventlog. That changes every product on eventlog, and a released
    default, to save test time.
  - D: a higher per-test bound, or moving the case out of the lane. The first is waiting longer.
    The second changes what a required check runs, which is the operator's call, not a default.
- D2 (default A): the setting's unit and range, and who enforces it.
  - A (default): whole seconds from 1 to 10, default 10.
    - `PostgresStore::open` refuses a `Database` whose bound is outside that range before anything
      connects, naming the bound and the range, as `Lease::connect` refuses a term
      (`postgres.rs:446-452`).
    - `database()` refuses the setting before anything connects, naming the setting, its variable
      and the value.
    - The most is 10 because `postgres_store_wait` (`postgres.rs:100-109`) and `PUBLISH_WAIT`
      (`sqlite.rs:1474-1481`) are derived from 10 s. A shorter bound leaves both upper bounds, so
      neither changes.
    - The range is a test knob, not a tuning range: a lower value makes slow writes fail sooner and
      buys a deployment nothing. The docs row says so.
  - B: whole seconds from 1 to 86400, like `database_lease`. Then `postgres_store_wait` becomes a
    method of `Database`, its caller at `database.rs:914-927` changes, and `PUBLISH_WAIT` is
    derived from the store's value. It is a wider change that no consumer asks for.
  - C: milliseconds. The lease and the other `database_*` settings count whole units, and no case
    needs less than a second.
- D3 (default A): the value the case runs.
  - A (default): 3 s, above the store's 2 s lock wait (eventlog `src/pool.rs:229`), keeping the
    production order of the two (lock wait shorter than the transaction bound).
    - `PAUSED_TAKEOVER` becomes `2_000 + 3_000 + 1_334` ms, keeping its sum of the lease, the idle
      timeout and one ask.
    - Both replicas get the setting. `LEASE` stays 2 s.
  - B: 2 s. That saves about 1 s, but the transaction bound then equals the lock wait.
  - C: 1 s. An ordinary write of the leader waiting behind a lease renewal (up to a third of 2 s)
    nears a 1 s deadline under lane load, and the case would fail at random.
- D4 (default A): what the story takes in.
  - A (default): only the named case. The foreign-table-lock case does not wait on this bound: its
    `t2` ends at the 2 s lock wait, and its length is its own 11 s hold (Why § 4).
  - B: also cut that case's hold to just past 2 s. That is a test-only change of another
    mechanism, with a comment premise to correct, and better as a story of its own.
- D5 (B, the operator's decision of 2026-12-01): where it is delivered.
  - A: the first wave after wave 56, before any further feature story, as a lane defect.
    It shares no source file with `story:cross-component-view-refused` (Scope).
  - B (taken): join wave 56 as its second unit, beside `story:cross-component-view-refused`. The
    operator took it on 2026-12-01, so the lane defect is fixed in the wave that follows its
    failure.
- D6 (default A): the pause search (`replicas.rs:960-975`).
  - A (default): left as it is. On the 13 runs it took at most 3.0 s (Why § 2), and the story
    claims only the 7 s it removes. The remaining worst case, about 18 s, is stated, not fixed.
  - B: the sibling's search (`adversary_w31_u6.rs:1712-1721`: commands with no gap, a resume
    sleep that varies per try) with a search deadline of 4 s. That bounds a passing run near 10 s,
    but a slow search then becomes a red run instead of a slow one.

## Acceptance

Each test ends within 60 s. The lane's parallel part stays within its 100 s, and each lane test
within 15 s. No new test reaches a network beyond the loopback database, and none makes a model
call. New cases go into existing modules of each crate's `tests/<crate>/main.rs` binary.

- `spindle-kernel` `postgres::the_store_transaction_bound_defaults_to_ten_seconds`: not ignored,
  reaches no database. `Database::new(url)` holds a transaction bound of 10 s, and
  `postgres_store_wait()` is still 12 s. It fails before the change, because the field does not
  exist. It runs under 1 s.
- `spindle-kernel` `postgres::a_store_transaction_bound_outside_one_to_ten_seconds_is_refused`:
  not ignored, reaches no database.
  - For bounds of 0 s, 999 ms, 10.001 s and 11 s, `PostgresStore::open` on a loopback URL with no
    listener answers `StoreError::Backend` naming the bound and "from 1 s to 10 s".
  - Its message names no unreachable server, since nothing connected.
  - It fails before the change, because the field does not exist. It runs under 1 s.
- `spindle-cli` `postgres::a_malformed_transaction_timeout_setting_is_refused_before_connecting`:
  not ignored, reaches no database. It sits beside
  `a_malformed_lease_setting_is_refused_before_connecting`
  (`crates/spindle-cli/tests/spindle-cli/postgres.rs:383-400`).
  - For each of `soon`, `0`, `-2`, `1.5` and `11`, `run` exits 1 naming
    `database_transaction_timeout`, `SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT` and the value.
  - Its stderr does not say `no connection`.
  - It fails before the change: the setting is not read, and `run` tries to connect. It runs under
    3 s.
- The paused-leader case, its leader and standby given `database_transaction_timeout` 3: the
  standby prints "took the lease of board" within `PAUSED_TAKEOVER` (6.334 s) of the pause. Every
  assertion at `replicas.rs:996-1035` still holds. It fails before the change: the setting is not
  read, the server keeps the paused session for 10 s, and the line comes after 6.334 s.
- The test count: on the unit's commit, `task kpi:take` writes `test.workspace.tests` as the base's
  count plus 3, the three new tests above that are not ignored, into `kpi/baseline/test.json`.
  `test.workspace.skipped` does not change, since no ignored test is added. `task check:kpi` passes
  on that commit.
- On the CI run of this change's pull request, in the PostgreSQL job:
  - the case's PASS line reads at most 7.5 s;
  - `each-test-within` passes at 15 s;
  - `check:kpi JOB=postgres LANES=test` passes, so `test.postgres.run_ms` stays inside its 35 % band.
  - The report quotes the case's line, the `within:` line and every lane test over 5 s with its
    time. No re-run is planned. The lane's slowest test over 20 attempts is not required.
- `task check:postgres` passes locally, and the case reads at most 7.5 s in its JUnit report
  (`target/nextest/postgres/junit.xml`).
- Guard: `git diff` against the base shows no change to any of these:
  - `Taskfile.yml:282-283` (`within.sh 100`, `each-test-within.sh 15`);
  - `.config/nextest.toml`;
  - `crates/spindle-cli/src/cli.rs`;
  - `replicas.rs:31` (`LEASE`);
  - the eventlog pin (`crates/spindle-kernel/Cargo.toml:22-24`);
  - the migration's `PoolOptions` (`postgres.rs:162-168`);
  - `crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs`.
- Guard: `website/docs/concepts/environment-and-admission.md` has a row for
  `database_transaction_timeout` in the settings table, after `:543`. The row names its range, its
  default, that it is for tests, and that `run`, `run --component`, the egress lanes and
  `state move`'s stores honour it while `store migrate` and the lease's connection do not. The text
  at `:697-711` names the setting beside the 10 s. `task docs-check` passes.
- `task check` passes locally. Each added test is timed, and any over 5 s is named with its time.

## Scope

Each line is **cited** (read at 13b6ea739) or **inferred**.

- **The bound (D1, D2), product code:**
  - `crates/spindle-kernel/src/postgres.rs`, cited:
    - `Database` (`:53-72`) gains the transaction bound;
    - `Database::new` (`:75-87`) sets it to `PoolOptions::default().transaction_timeout`, as it
      sets `pool` at `:83`;
    - the `Debug` impl (`:89-99`) lists it;
    - `PostgresStore::open` (`:185-193`) checks its range before `config` and passes it;
    - `store_wait` (`:100-109`) and the migration's options (`:162-168`) are unchanged.
  - `crates/spindle-cli/src/database.rs`: the module's list of settings (`:5-9`), `database()`
    (`:134-153`), and a reader for the range beside `lease_term` (`:271-287`). Cited.
- **The case:**
  - `crates/spindle-cli/tests/spindle-cli/postgres/replicas.rs`, cited:
    - the module comment (`:10-11`);
    - `PAUSED_TAKEOVER` and its comment (`:911-914`);
    - the case (`:916-1036`), which starts its two replicas with the setting instead of through
      `leader_and_standby` (`:273-278`). The search loop (`:960-975`) is unchanged under D6 A.
  - `crates/spindle-cli/tests/spindle-cli/postgres.rs`: `SETTINGS` (`:27-34`) gains
    `SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT`, so a caller's value never reaches a case; the
    new refusal case follows `:383-400`. Cited.
  - `crates/spindle-kernel/tests/spindle-kernel/postgres.rs`: the two new cases, among the cases
    there that reach no database (as `:752`). Placement inferred.
- **KPI:** `kpi/baseline/test.json` (`:3-5`, `test.workspace.tests`), taken by `task kpi:take` on
  the unit's commit. Cited.
- **Documents:**
  - `website/docs/concepts/environment-and-admission.md`: a table row after `:543`, and the
    paragraph at `:697-711`, where the 10 s idle timeout and deadline are now named by the setting.
    Cited.
  - `CHANGELOG.md` `## [Unreleased]` (`:7`). Cited.
  - Unchanged, cited:
    - `README.md:235`, which lists only the settings that say where the database is;
    - `AGENTS.md:40`, which names the settings as `database_*`;
    - `website/docs/reference/cli.md`, since no flag is added.
- **Read only, cited:**
  - `Taskfile.yml:257-286`, `scripts/each-test-within.sh`, `.config/nextest.toml`;
  - `crates/spindle-cli/src/cli.rs:1264-1271`, the settings `store migrate` reads; migrate keeps
    its own 60 s options;
  - `crates/spindle-cli/src/database.rs:914-927`, `egress.rs:190-192`, `state.rs:82`;
  - `crates/spindle-kernel/src/state_move.rs:221-224`, `:419-420`;
  - `crates/spindle-kernel/src/sqlite.rs:1474-1481`, `:3257-3260`;
  - `crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs`;
  - eventlog `src/pool.rs:116-125`, `:221-234`, and `src/lib.rs:358-390`, `:2513-2518`.
- **Collisions with `story:cross-component-view-refused` (wave 56, U1):**
  - `kpi/baseline/test.json`, the `test.workspace.tests` line (`:3-5`). U1 moved it
    (2831 → 2846, commit 45adb45ce), and this story moves it by its own three tests. Rule (the
    coordinator's): each unit takes its own count with `task kpi:take`, so its own `task check`
    passes. The coordinator resolves the line at merge by taking the count once on the integration
    commit, after both units are merged, as wave 54 did. Cited.
  - `CHANGELOG.md`: both add an entry under `## [Unreleased]` (`:7`). These are adjacent lines,
    resolved by whichever merges second. Cited.
  - `crates/spindle-cli/tests/spindle-cli/`: U1 adds `split_view.rs` and its `mod` line in
    `main.rs`. This story edits `postgres.rs` and `postgres/replicas.rs` and adds no module, so
    there is no shared file. Cited from U1's Scope and diff.
  - U1's source files are `crates/spindle-host/src/host.rs`, `host/reader.rs` and `lib.rs`,
    `crates/spindle-ingress/src/surface.rs`, and `crates/spindle-cli/src/component.rs`, `front.rs`
    and `main.rs`. Its fixture is `crates/spindle-cli/tests/fixtures/split-view`, and its documents
    are `AGENTS.md`, `docs/design/spindle.md` and `website/docs/concepts/specification.md`. This
    story touches none of these. The kernel's `lib.rs` is not touched either: `Database` is already
    exported (`crates/spindle-kernel/src/lib.rs:85-88`). Cited.
- **Not in this story:**
  - the foreign-table-lock case's 11 s hold (Why § 4, D4 B);
  - the pause search's bound (D6 B);
  - the state move's 5 s waits (`state_move.rs:369`, `:378`) and the four tests that wait them out;
  - the cases whose waits are their own holds, triggers, leases or CPU work (Why § 4);
  - the server-wide feed watermark, by which one lane test's open write transaction delays every
    other test's feed reads (Why § 2). This story shortens one hold of it and does not change the
    mechanism.

## Delivered

Wave 56, unit U2, merged into wave/56 at 70a3b5825 (unit 0d2bb83cd, adversary cases e3558bd3d merged at 64c89176e, docs fix f3285859c). A PostgreSQL store's transaction bound is the field `Database::transaction_timeout`, 10 s by default, which the server's idle timeout of the store's sessions and each store operation's deadline follow. `PostgresStore::open` refuses a bound outside 1 s to 10 s. The CLI reads it from the setting `database_transaction_timeout`, whole seconds from 1 to 10, and exits 1 naming it before anything connects when the value is malformed or out of range. The stores of `run`, `run --component`, the egress lanes and `state move`'s target apply it; `store migrate` and the lease's connection do not. The PostgreSQL lane's paused-leader case runs the bound at 3 s: 4.154 s on the unit's run of `task check:postgres` (233 passed, the slowest 11.407 s, each within 15 s), against 10.7 to 13.0 s on 13 CI runs and 18.0 s on CI run 46648713164.

The adversary found no red case. It added four cases: the kernel opens a store at 1 s and at 10 s and refuses a bound a nanosecond past either edge; `run` accepts 1, 10 and an empty value and refuses further malformed values before it connects. Two of them fail against range-check mutants the unit's suite let through (1 s refused, 10 refused). Its finding F3: the setting is read where every command reads the database settings, so `store migrate` and the lease's connection exit 1 on a malformed value too; the settings row on the environment page now says so.

Changed from the plan, during the wave:

- The foreign-table-lock case and the pause search stay as they were (D4, D6).
- The workspace test count rose from 2831 to 2834 in the unit and by four more with the adversary's cases; the wave's count is taken once on the integration commit.
