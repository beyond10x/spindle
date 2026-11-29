---
format: aep.planning-md/3
id: review-result:wave39-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 39 U2
relations:
- reviews: story:stdin-sigterm-cleanup-steady
revision: 1
---
unit: story:stdin-sigterm-cleanup-steady; head 3fc70649c plus 622c893d8 (adv/w39-u2)
verdict: CONFIRMED
cases: executed 782→786, red 1
origin: introduced 1 / pre-existing 0 / undecided 1
wrote-outside-worktree: <local path> (logs, stress.sh, commit-msg.txt), this file
needs-coordinator: whether the SIGHUP case (red, outside the story's claim) stays on the unit branch or moves to a backlog draft

## 1. Diff stat (622c893d8 against 3fc70649c)

 crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs | 136 +++++
 1 file changed. Test file only; no implementation path touched.

## 2. Cases added (crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs)

Helpers: `StdinRun::signalled(&[Signal])` (send any signals, wait for exit), `StdinRun::declared()`
(one DeclareEnvironment line written and answered).

- :711 `a_stdin_run_hung_up_on_removes_its_temporary_state`: after one write, SIGHUP; asserts the
  directory is gone. RED. Run alone (first execution):
    FAIL [0.031s] adversary_unserved::a_stdin_run_hung_up_on_removes_its_temporary_state
    panicked at adversary_unserved.rs:716:5: the temporary state .../target/tmp/.tmph1Vena/.tmpkhIuDp
    is left behind holding Some(["state.sqlite", "state.sqlite-shm", "state.sqlite-wal"]) after
    SIGHUP (ExitStatus(unix_wait_status(1))): ["b10x-spindle: state is kept in ..., removed when the run ends"]
- :727 `a_stdin_run_interrupted_while_its_store_opens_leaves_no_state`: SIGINT at the 16 delays,
  asserts 130 and removed (CHANGELOG claim). GREEN, 0.380 s.
- :746 `a_stdin_run_signalled_twice_while_its_store_opens_leaves_no_state`: SIGTERM then SIGINT back
  to back at the 16 delays, asserts 130 or 143 and removed. GREEN, 0.392 s.
- :768 `a_stdin_run_signalled_as_its_stdin_ends_leaves_no_state`: one write, stdin closed, SIGTERM at
  the 16 delays, asserts 0 or 143 and removed (normal exit racing the signal thread). GREEN, 0.526 s.

Stress (scratch stress.sh, not on slot as a script; cargo through the shim): the three green cases
plus the unit's three signal cases, 20 runs of the six in parallel: 20 of 20 green.

## 3. Suite runs (after the cases existed)

`cargo nextest run --locked -p spindle-cli --test spindle-cli --no-fail-fast`, exit 100:
  FAIL [0.043s] adversary_unserved::a_stdin_run_hung_up_on_removes_its_temporary_state
  Summary [13.872s] 786 tests run: 785 passed, 1 failed, 115 skipped
Same with my four cases deselected by name (`-E 'not (test(=...)...)'`), exit 0:
  Summary [18.133s] 782 tests run: 782 passed, 119 skipped
(`slot task ui` run once first. Afterwards one rustfmt-only line change in the double-signal case;
fmt --check and clippy -D warnings on spindle-cli tests clean.)

## 4. Findings

F1 SIGHUP leaves the temporary state. crates/spindle-cli/src/main.rs:1192 registers SIGINT and
SIGTERM only; the run prints "removed when the run ends" (:1025) and `run --help` says the same
(cli.rs:319-320). Measured: case :711 red, exit status 1 (killed by SIGHUP), directory left holding
state.sqlite, -shm, -wal. What reaches it: an interactive `run` reading stdin whose terminal closes or
whose SSH session drops. Not claimed by the story or the CHANGELOG. Verdict CONFIRMED, severity
warning. Origin undecided: the base 8dac6008d:main.rs:1181 registers the same two signals (read, not
run). Fix (named, not applied): add SIGHUP to the set (exit 129), and to the CHANGELOG line.

F2 The regression case `a_stdin_run_signalled_while_its_store_opens_leaves_no_state`
(adversary_unserved.rs:508) catches a removed gate only probabilistically: by the unit's own count
28 of 50 runs went red on the unfixed main.rs, so about 44 % of runs would stay green on the
regression. Accepted by plan D2 (D2 B only at 0 of 50). Verdict CONFIRMED, origin introduced,
severity note. A deterministic red needs a hook in main.rs; none can be built from outside (a test
lock on state.sqlite stalls the open but the old code exits 143 with the directory gone).

## 5. Attacked, not broken

- SIGINT at the 16 delays: 130, removed (case :727).
- Two signals back to back: one handled, removed (case :746).
- Signal racing the normal end after stdin closes: removed; std's remove_dir_all ignores NotFound,
  so the two concurrent removals do not fail each other (case :768).
- Signal after a write: no file is made after open; -wal and -shm already exist after open (seen in
  F1's listing) and the stdin run opens no second connection (egress refused at main.rs:948; the
  reading handle in sqlite.rs:2333 is reached only from serve/host paths).
- Poisoned gate: both lock sites use `unwrap_or_else(PoisonError::into_inner)`.
- Open fails while a signal comes: guard drops on `?`, TempDir drop and the signal thread both
  remove; exit 1 or 143, no state left (read; not reachable from outside: fresh 0700 directory).
- Deadlock: the main thread takes the gate once; the signal thread takes it only to exit; Rust's
  exit cleanup uses try_lock on stdout, so the held stdout lock does not block exit.
- Debug pause: none in main.rs (no env read, no cfg(debug_assertions) added).
- component.rs:81 and serve.rs:334: flag-polled signals, main thread removes by drop; not the same
  concurrent-removal shape, and the CHANGELOG claims neither.
- CHANGELOG cause ("up to about 10 ms", files left): consistent with the code; the red run's output
  was not available to me, so not checked against it.

## 6. Paths written outside the worktree

<local path> (ui.log, build.log,
hup.log, three per-case logs, stress.sh, stress.log, stress/run-1..20.log, suite-after.log,
suite-before.log, clippy.log, commit-msg.txt) and this file. Build output in the worktree's target/.

## 7. Findings block

```findings
- file: crates/spindle-cli/src/main.rs
  line: 1192
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: undecided
  message: a stdin run ended by SIGHUP leaves its temporary state although the run and its help say it is removed when the run ends
- file: crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs
  line: 508
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the regression case detects a removed open gate in about 56 % of runs, so a regression passes it in about 44 %
```
