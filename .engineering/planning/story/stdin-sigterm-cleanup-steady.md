---
format: aep.planning-md/3
id: story:stdin-sigterm-cleanup-steady
kind: story
status: implemented
title: A stdin run removes its temporary state on SIGTERM in every run
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T02:20:34Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T02:20:34Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T04:21:09Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

A stdin run (`b10x-spindle run` with its state kept in a temporary SQLite directory) that gets
SIGTERM after it printed "state is kept in" removes that directory and exits 143, whatever the
store is doing when the signal comes: while it opens, or after a write.
`adversary_unserved::adversary_stdin_run_removes_its_temporary_state_on_sigterm` passes in 20 of 20
runs inside the full `spindle-cli` nextest run.

Out of scope: a signal before the handler thread starts (`crates/spindle-cli/src/main.rs:1021-1022`,
after the directory is made and before `removed_on_signal` registers) ends the run by the default
SIGTERM disposition; no test signals before the printed line.

## Why

Wave 32's U3 implementor saw the test fail once in a full `spindle-cli` run on `unit/w32-sigterm`
and pass 8 of 8 alone. Read at 9e4fdd80f, the stdin path in `crates/spindle-cli/src/main.rs`
starts the signal thread (`removed_on_signal`, `:1178-1195`, a `signal_hook::iterator` thread, not
an async signal handler) at `:1022` and prints "state is kept in" at `:1023`, both before
`SqliteStore::open` at `:1027`. That open runs `provisioned` (`crates/spindle-kernel/src/sqlite.rs:378-384`),
which creates the directory again (`create_dir_all`, since 5d282ca1c) and the file. The signal
thread calls `remove_dir_all` and then `process::exit` while the main thread keeps running, so the
directory can be made again after its removal, or `remove_dir_all` can fail with ENOTEMPTY while
SQLite creates `-wal` or `-shm`; the error is ignored. The test signals as soon as it sees the
printed line (`adversary_unserved.rs:354,366`). This is a reading of the code, not yet a
reproduction.

## Acceptance

- `adversary_unserved::a_stdin_run_signalled_while_its_store_opens_leaves_no_state` spawns the
  stdin run once per delay in a fixed list written in the test (no randomness), signals each that
  long after the printed line, and asserts the directory is gone and the run exited 143; it runs
  under 60 s.
- Red first: against the unchanged `main.rs` that test fails in at least 1 of 50 runs through the
  pool, and the unit reports the count. If 0 of 50 fail, the unit takes D2 B: a test-only pause
  between the printed line and the open, read from an environment variable only under
  `cfg(debug_assertions)` (or an equivalent the unit names), and the test sets it, so the red is
  deterministic. The fix lands only after a red.
- With the fix, that test passes 50 of 50 runs through the pool, and the directory is gone after
  each.
- `adversary_unserved::a_stdin_run_signalled_after_a_write_removes_its_state`: after one line is
  written and answered, SIGTERM leaves no directory.
- `adversary_unserved::adversary_stdin_run_removes_its_temporary_state_on_sigterm` passes 20 of 20
  runs in the full `spindle-cli` nextest run.
- `CHANGELOG.md` `[Unreleased]` `### Fixed` names the cause the red run showed.

## Accepted additions

The coordinator accepted three changes the filed story did not ask for:

- `adversary_stdin_run_removes_its_temporary_state_on_sigterm` and
  `a_stdin_run_signalled_after_a_write_removes_its_state` assert exit status 143; an open that
  fails and exits 1 is the race's second symptom.
- The doc comment of `adversary_stdin_run_removes_its_temporary_state_on_sigterm`
  (`adversary_unserved.rs:349-350`) says the directory is removed when the run ends, as the run
  prints (`main.rs:1024`), instead of the old defect.
- If the reproduction goes red in 0 of 50 runs, a test-only pause between the printed line and the
  open makes the red deterministic: `main.rs` reads it from an environment variable only under
  `cfg(debug_assertions)` (or an equivalent the unit names), and the test sets it. It replaces the
  filed story's exit, "a written finding that none was found in 50 runs under load", which is
  dropped.

## Scope

Derived 2026-11-29 by `story-scoper` at 9e4fdd80f. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-cli`, the stdin run's temporary SQLite state: `execute`'s
  `(Some("sqlite"), None)` arm, `crates/spindle-cli/src/main.rs:1020-1028`, and `removed_on_signal`,
  `main.rs:1178-1195` — cited
- **Files:** `main.rs:1021-1027` (the handler thread at :1022 and the line at :1023, both before
  `SqliteStore::open` at :1027) and `main.rs:1186-1190` (the thread removes and exits while the main
  thread runs) — cited
- **Read, not changed:** `crates/spindle-kernel/src/sqlite.rs:378-384` (`provisioned` makes the
  parent directory and the file); the `--state` callers rely on it
  (`crates/spindle-host/src/host.rs:3123,3176,3228`) — inferred
- **Tests:** `crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs:349-377` (the test, which
  never checks the exit status) and its helper `Running` at :142-197 — cited
- **Documents:** `CHANGELOG.md` `[Unreleased]`, a `### Fixed` entry — cited
- **Product change needed:** yes, in `main.rs`; the race is in the code — inferred
- **Would collide with:** any unit that touches `main.rs` `execute` or the signal helpers
  (`main.rs:394-414`, `:1178-1195`), any unit that edits `adversary_unserved.rs`, and the
  `CHANGELOG.md` `[Unreleased]` section — cited
- **Safety fact:** after `SqliteStore::open` returns, the store's WAL mode (eventlog-sqlite,
  `PRAGMA journal_mode=WAL`) creates no new files in the directory, so serialising the open against
  the signal thread closes the window and `provisioned`'s `create_dir_all` can stay — unproven
- **Not in this story:** `crates/spindle-cli/src/component.rs:81` and `serve.rs:334` may have the
  same shape; not read — inferred

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29, revised after
the plan critics' round 1 where noted.

- D1 a shared gate (`Arc<Mutex<()>>`): the main thread holds it across `SqliteStore::open`; the
  signal thread takes it, removes the directory and exits while holding it. All in `main.rs`.
- D2 the reproduction is a committed test that signals the stdin run at fixed delays listed in the
  test; each run is under 1 s. Revised: if it goes red in 0 of 50 runs on the unchanged `main.rs`,
  D2 B (a test-only pause between the printed line and the open) makes the red deterministic.
- D3 the existing test checks exit status 143 (an accepted addition).
- D4 the stale doc comment at `adversary_unserved.rs:349-350` is rewritten in the same unit (an
  accepted addition).

## Delivered

Wave 39, unit U2, merged into wave/39 at 9695fb0eb (unit 3fc70649c, round 2 02b3b0fe4, adversary 622c893d8). Adversary round 1 confirmed the fix, added 4 cases and found one red: SIGHUP left the state behind. Round 2 fixed it.

Changed from the plan, during the wave:

- SIGHUP is handled like SIGTERM and SIGINT and exits 129, because the run prints and its help says that the state is removed when the run ends; a closed terminal or a dropped SSH session sends SIGHUP. The CHANGELOG has a second bullet for it.
- The adversary's cases cover SIGINT at 16 delays, two signals back to back and a signal as stdin ends; the 7 signal cases ran 20 of 20 green.
- The fixed-delay case goes red in about 56 % of runs with the gate removed (28 of 50 before the fix); the plan's decision accepts that and no debug pause was added.
