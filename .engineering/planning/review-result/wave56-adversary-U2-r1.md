---
format: aep.planning-md/3
id: review-result:wave56-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
unit: wave 56 U2 story:postgres-lane-lease-case-headroom, unit commit 0d2bb83cd (cases at e3558bd3d on adv/w56-pglease)
verdict: CONFIRMED (no red case on the unit commit; two edge mutants the unit's suite misses, both caught by the added cases)
cases: executed 603→605 (spindle-kernel), 1011→1013 (spindle-cli), red 0
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 14 paths, all in the assigned scratch directory (part 6); the 2.7 GB mutant copy is deleted locally
needs-coordinator: the 4 added cases move `test.workspace.tests` in `kpi/baseline/test.json` by 4 if adopted

## 1. Diff (`git --no-pager diff --stat 0d2bb83cd e3558bd3d`)

```
 .../tests/spindle-cli/adversary_w56_u2.rs          | 125 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 .../tests/spindle-kernel/adversary_w56_u2.rs       |  67 +++++++++++
 crates/spindle-kernel/tests/spindle-kernel/main.rs |   2 +
 4 files changed, 195 insertions(+)
```

All four paths are test files. No implementation file was touched. The kernel module is
registered under `#[cfg(feature = "postgres")]`, as `postgres` is.

## 2. Cases added

No case reaches a database. Each uses a loopback URL on port 1, where nothing listens. A value
the check admits therefore ends at the connection ("no connection to PostgreSQL"), and a value it
refuses ends before the connection.

First runs, cases alone:

- `cargo nextest run -p spindle-kernel --locked --no-fail-fast -E 'test(adversary_w56_u2)'`
  exited 0: 2 passed.
- `cargo nextest run -p spindle-cli --locked --no-fail-fast -E 'test(adversary_w56_u2)'` exited
  0: 2 passed.

1. `adversary_w56_u2_a_bound_at_either_edge_passes_the_range_check`
   (`crates/spindle-kernel/tests/spindle-kernel/adversary_w56_u2.rs:28`). `PostgresStore::open`
   with a bound of 1 s, 10 s and 5.5 s is not refused as out of range and fails at the
   connection. **GREEN now** (0.009 s). It catches mutant K (part 3):
   ```
   panicked at crates/spindle-kernel/tests/spindle-kernel/adversary_w56_u2.rs:35:9:
   1s is inside 1 s to 10 s and is refused as outside: store: a store transaction bound of 1s is not from 1 s to 10 s
   ```
2. `adversary_w56_u2_a_bound_a_nanosecond_past_either_edge_is_refused` (kernel `:49`). The
   bounds are 1 ns, 1 s - 1 ns, 10 s + 1 ns, `u64::MAX` s and `Duration::MAX`. Each is refused
   before connecting, and the message names the bound and "from 1 s to 10 s". **GREEN now**
   (0.009 s).
3. `adversary_w56_u2_one_ten_and_empty_pass_the_setting_and_reach_the_connection`
   (`crates/spindle-cli/tests/spindle-cli/adversary_w56_u2.rs:75`). `run` with
   `database_transaction_timeout` set to `1`, `10`, `7` or the empty string exits 1 with
   "no connection" and does not name the setting. The empty string is read as not given, as
   for every `database_*` setting. **GREEN now** (0.088 s). It catches mutants K and C:
   ```
   K: panicked at crates/spindle-cli/tests/spindle-cli/adversary_w56_u2.rs:86:9:
      "1" passes the setting and fails at the connection: b10x-spindle: opening the PostgreSQL store of rally-player-east: store: a store transaction bound of 1s is not from 1 s to 10 s
   C: panicked at crates/spindle-cli/tests/spindle-cli/adversary_w56_u2.rs:81:9:
      "10" is a whole number of seconds from 1 to 10, or not given, and is refused: b10x-spindle: database_transaction_timeout (SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT) is "10", not a whole number of seconds from 1 to 10
   ```
4. `adversary_w56_u2_more_malformed_values_are_refused_before_connecting` (cli `:97`). The
   values are `" 3"`, `"3 "`, `10.0`, `1e1`, `0x3`, `18446744073709551615`,
   `18446744073709551616` and `-0`. Each exits 1 before connecting and names the setting, its
   variable and the value, and never the password. **GREEN now** (0.170 s).

No case runs over 0.2 s.

## 3. Suite, run after the cases existed

- `cargo nextest run -p spindle-kernel --locked --no-fail-fast` exited 0:
  `Summary [4.383s] 605 tests run: 605 passed, 94 skipped`.
- The same with `-E 'not test(adversary_w56_u2)'` exited 0:
  `Summary [5.280s] 603 tests run: 603 passed, 96 skipped`.
- `cargo nextest run -p spindle-cli --locked --no-fail-fast` exited 100:
  `Summary [20.020s] 1013 tests run: 1010 passed, 3 failed, 117 skipped`. The 3 failures are
  `deploy::the_ui_is_served_from_the_binary`,
  `observe_panel::the_panel_is_one_self_contained_page` and
  `observe_panel::the_panel_may_be_framed`. They fail because this worktree has no `ui/dist`, the
  same 3 as in U1's round. They are not findings.
- The same with `-E 'not test(adversary_w56_u2)'` exited 100:
  `Summary [12.423s] 1011 tests run: 1008 passed, 3 failed, 119 skipped`. The 3 failures are the
  same UI cases.
- `cargo clippy -p spindle-kernel -p spindle-cli --tests --locked -- -D warnings` exited 0.
  `rustfmt --check --edition 2024` is clean on both new files.
- The PostgreSQL lane was not run: no case was added to it.

The mutant runs used a `git archive` copy of 0d2bb83cd plus the four test files, in the scratch
directory, built through the pool:

- **K and C together**:
  - K: `crates/spindle-kernel/src/postgres.rs:201`, `bound < Duration::from_secs(1)` changed to
    `<=`.
  - C: `crates/spindle-cli/src/database.rs:304`, `(1..=longest.as_secs())` changed to
    `(1..longest.as_secs())`.
  - Command: `cargo nextest run -p spindle-kernel -p spindle-cli --locked --no-fail-fast -E
    'test(adversary_w56_u2) | test(transaction_timeout) | test(transaction_bound)'`.
  - Result: exit 100, `7 tests run: 5 passed, 2 failed`. The unit's three cases pass:
    `the_store_transaction_bound_defaults_to_ten_seconds`,
    `a_store_transaction_bound_outside_one_to_ten_seconds_is_refused` and
    `a_malformed_transaction_timeout_setting_is_refused_before_connecting`. Cases 1 and 3 fail.
- **C alone** (K reverted in the copy):
  - Command: `-p spindle-cli -E 'test(adversary_w56_u2) | test(transaction_timeout) |
    test(lease_setting)'`.
  - Result: exit 100, `4 tests run: 3 passed, 1 failed`. The unit's case passes. Case 3 fails on
    `"10"`, and the mutant's refusal contradicts itself: `is "10", not a whole number of seconds
    from 1 to 10`.

The paused-leader lane case runs only at 3, so it stays green under both mutants. That is
inferred from the code, not run. No other case sets the bound to 1 s or 10 s through `open` or
the setting. The default of 10 s is never routed through the range check by a fast case, so
mutant K is not covered by the defaults case either.

## 4. Findings (they cover 0d2bb83cd)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-kernel/src/postgres.rs:201 | CONFIRMED | introduced | No unit case opens a store with a bound inside the range at its lower edge. With mutant K, `PostgresStore::open` refuses 1 s, and the unit's cases stay green (run). Fix: adopt cases 1 and 2. | `run` with `database_transaction_timeout` 1, a value the docs row and the CLI's own refusal text admit. Severity: note. |
| F2 | crates/spindle-cli/src/database.rs:304 | CONFIRMED | introduced | No unit case sets `database_transaction_timeout` to a valid value outside the lane. With mutant C, `run` refuses `10`, the documented default, and the unit's case stays green (run). Fix: adopt cases 3 and 4. | An operator who writes the default out, `SPINDLE_SETTING_DATABASE_TRANSACTION_TIMEOUT=10`. Severity: note. |
| F3 | crates/spindle-cli/src/database.rs:1275 | CONFIRMED | introduced | The unit reads the setting inside `database()`, so `store migrate` (:1275) and `Leases::connect` (:355) also refuse a malformed value. The docs row (environment-and-admission.md:544) says both "do not" honour it. `database_lease`, by contrast, is read outside `database()`, and migrate never sees it. Reasoned from the code, not run. Fix: either name in the row that both still check the value, or read the setting where the stores open. | A shared environment whose value is out of range, for example 30, makes `store migrate` exit 1 over a setting migrate does not use. Severity: note. |

## 5. Attacked and not broken

- Kernel edges: 0, 1 ns, 999 ms, 1 s - 1 ns and 10 s + 1 ns, 10.001 s, 11 s, `u64::MAX` s and
  `Duration::MAX` are refused before connecting. 1 s, 5.5 s and 10 s pass (cases 1 and 2, and
  the unit's case).
- CLI edges: `soon`, `0`, `-2`, `-0`, `1.5`, `10.0`, `1e1`, `0x3`, `11`, `u64::MAX`,
  `u64::MAX` + 1 and a leading or trailing space are refused before connecting. `1`, `7`, `10`
  and empty pass (cases 3 and 4, and the unit's case). `+3` parses as 3 (`u64::from_str`), the
  same as `database_pool` and `database_lease` read. Not raised.
- Who honours it:
  - `run`'s stores, `run --component` (`component_stores`), the egress lanes' second handle
    (egress.rs:191) and `state move`'s targets (state.rs:82, `StateTarget::open`) all build
    their `Database` with `database()` and open through `PostgresStore::open`, which passes the
    bound (postgres.rs:213).
  - `StateTarget::open` retries only on `Overloaded`, so a range refusal is not retried for
    `OPEN_WAIT`.
- Who ignores it:
  - `store migrate` builds its own `PoolOptions` (postgres.rs:172-178).
  - `Lease` connects through `session()` with its own statement and lock waits.
  - The move's lock session clears its idle timeouts.
  - Each of these reads only the URL, CA and schema. The one gap is the refusal (F3).
- Derived waits at 1..10:
  - `postgres_store_wait` stays 12 s from the default, an upper bound for every allowed value.
    So the lease thread's closing wait (database.rs:953) stays long enough.
  - `PUBLISH_WAIT` (30 s) bounds the feed's wait for other stores' transactions, which may
    still run at 10 s. Each ask of the feed is its own store operation, so a short bound does
    not cut the 30 s wait.
- A slow but live transaction: the server's timeout counts idle time inside a transaction only.
  eventlog's client deadline is the same value, as the docs row says. A store operation the
  deadline cuts is retired with a server-side cancel (eventlog pool.rs:861-938), so the server
  ends its statement and the connection does not go back to the pool. Not raised.
- Paused-leader case:
  - It still asserts the standby's "took the lease of board" within 6.334 s, `t2` written by
    the new leader, the old leader exiting 1, the in-flight command `503`, every `201` held, and
    one `TaskOpened` per held task.
  - The inline start equals `leader_and_standby` (replicas.rs:274-279) plus the setting.
  - A store that ignored the setting would hold the paused session 10 s, which is past
    6.334 s, so the case fails.
- The documents: the field doc, `Database::new` doc, CHANGELOG entry, module doc and docs
  paragraph (:697-711) match the code. The docs row's consumer list matches, apart from F3.
  The crate has `publish = false`, so the new public field breaks no outside caller.

## 6. Paths written outside the worktree

All are under `<local path>`:

- logs: `u2-alone-kernel.log`, `u2-alone-cli.log`, `u2-mutant.log`, `u2-mutant-cli.log`,
  `u2-suite-spindle-kernel.log`, `u2-suite-spindle-kernel-deselected.log`,
  `u2-suite-spindle-cli.log`, `u2-suite-spindle-cli-deselected.log`, `u2-clippy.log`,
  `u2-suite.done`;
- scripts and messages: `u2-suite.sh`, `u2-commit-msg.txt`;
- this report, `U2-r1.md`;
- `mutant-u2/`: a `git archive` copy of 0d2bb83cd. With its `target/` it was 2.7 GB. It was
  deleted locally after the last mutant run. The build node may keep a mirror of that path,
  as it did for U1's copy. Nothing here can remove it there.

## 7. Findings block

```findings
[
  {"file": "crates/spindle-kernel/src/postgres.rs", "line": 201, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "no unit case opens a store at the 1 s edge, so a range check that refuses 1 s leaves every unit case green"},
  {"file": "crates/spindle-cli/src/database.rs", "line": 304, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "no fast case sets database_transaction_timeout to a valid value, so a reader that refuses 10, the documented default, leaves the unit's case green"},
  {"file": "crates/spindle-cli/src/database.rs", "line": 1275, "category": "contract-drift", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "the setting is read inside database(), so store migrate and the lease connect refuse a malformed value the docs row says they do not honour"}
]
```
