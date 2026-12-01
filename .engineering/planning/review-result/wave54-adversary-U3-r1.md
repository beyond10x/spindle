---
format: aep.planning-md/3
id: review-result:wave54-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 54 U3
relations:
- reviews: story:committed-events-survive-restart
revision: 1
---
unit: wave 54 U3 story:committed-events-survive-restart, at ae376862c (cases committed on adv/w54-restart as af6e16b25)
verdict: NEEDS-CHANGE
cases: executed 982→986, red 4 (1 new case; 3 others fail in the deselected run too: ui/dist not built in this worktree)
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 6 paths (part 6)
needs-coordinator: none

## 1. Diff

```
$ git --no-pager diff --stat ae376862c HEAD
 .../spindle-cli/tests/spindle-cli/split_restart.rs |   2 +
 .../spindle-cli/split_restart/adversary_w54_u3.rs  | 207 +++++++++++++++++++++
 2 files changed, 209 insertions(+)
```

Both paths are test files. `split_restart.rs` gains only `mod adversary_w54_u3;` at its end, so the
child module can reuse the parent's private process helpers. No existing case changed.

## 2. Cases added

File: `crates/spindle-cli/tests/spindle-cli/split_restart/adversary_w54_u3.rs`

| case | asserts | now |
|---|---|---|
| `a_served_run_between_two_split_runs_is_not_replayed` | split run files r-1 (acked, cursor saved); served `run --state <desk dir>` files r-2 (KeepCopy runs in process); split run again, files r-3: the split archive ran KeepCopy once (r-3 only) | **red** |
| `an_event_replayed_is_not_replayed_on_the_next_restart` | sent-but-not-run step, replay; desk SIGKILLed again, both restart, r-2 filed: KeepCopy ran 2 in all, no archive's stderr names KeepCopy | green |
| `an_envelope_unacknowledged_past_the_settle_bound_is_delivered_after_restart` | `SPINDLE_SETTING_SETTLE_WITHIN=1`, archive SIGSTOPped, r-1 answered non-2xx after 1 s, desk keeps turning 200 ms; SIGKILL both, restart: KeepCopy ran once | green |
| `database_lease_with_component_is_refused` | `store.durable` = postgres, `SPINDLE_SETTING_DATABASE_LEASE=30`, `run --component desk`: exit 1, stderr names `database_lease`, nothing listened | green |

The three green cases each close a gap that one of the brief's mutants would get through. I did not
build and run those mutants. The claims come from reading the code:

- "save it early" (drop `|| component.sender.unacknowledged() > 0` in `save_delivery`,
  `crates/spindle-host/src/host/component.rs`): no unit case catches it. In every unit case the call
  blocks in `settle_links` until desk is killed, so no save runs. The settle-bound case kills this
  mutant: the turn's `deliver()` after the failed call would save the head past r-1 and the restart
  would replay nothing (0 ≠ 1).
- "no save after the replay" (the replay not setting `published`): the unit's cases restart only
  once. The second-restart case kills it: r-1 is replayed again and refused by the archive.
- removing the `database_lease` check: no case covered it. The refusal case kills it: the error
  would then name `database_url`.
- "remove the replay" and "never save the cursor": the unit's cases 1 and 3 already catch them.

Red output, run alone before the suite (`cargo nextest run -p spindle-cli --test spindle-cli -E
'test(~split_restart::adversary_w54_u3::)'`, log `U3-r1-cases.log`; the rerun after a wording edit,
`U3-r1-cases2.log`, gives the same result at :74):

```
FAIL [   0.155s] (2/4) spindle-cli::spindle-cli split_restart::adversary_w54_u3::a_served_run_between_two_split_runs_is_not_replayed
thread '...a_served_run_between_two_split_runs_is_not_replayed' panicked at crates/spindle-cli/tests/spindle-cli/split_restart/adversary_w54_u3.rs:77:5:
assertion `left == right` failed: only r-3 is copied by the split archive; r-2's KeepCopy ran in the served run and was sent again:
{"component":"archive","listening":"127.0.0.1:33505","peers":{}}
{"cause":"delivered","outcome":"kept","ran":"restart.archive.KeepCopy"}
{"cause":"delivered","outcome":"kept","ran":"restart.archive.KeepCopy"}
{"cause":"delivered","outcome":"noted","ran":"restart.archive.NoteCopy"}
  left: 2
 right: 1
PASS [   0.067s] database_lease_with_component_is_refused
PASS [   0.168s] an_event_replayed_is_not_replayed_on_the_next_restart
PASS [   1.271s] an_envelope_unacknowledged_past_the_settle_bound_is_delivered_after_restart
Summary [   1.273s] 4 tests run: 3 passed, 1 failed, 1055 skipped
```

Every case runs under 2 s. None is over 5 s.

## 3. Suite

`cargo nextest run -p spindle-cli --no-fail-fast` (log `U3-r1-suite.log`), exit 100:

```
FAIL [   0.006s] (504/986) deploy::the_ui_is_served_from_the_binary
FAIL [   0.029s] (632/986) observe_panel::the_panel_is_one_self_contained_page
FAIL [   0.029s] (633/986) observe_panel::the_panel_may_be_framed
FAIL [   0.606s] (873/986) split_restart::adversary_w54_u3::a_served_run_between_two_split_runs_is_not_replayed
Summary [  10.453s] 986 tests run: 982 passed, 4 failed, 117 skipped
```

Same command with `-E 'not test(~split_restart::adversary_w54_u3::)'` (log
`U3-r1-suite-deselected.log`), exit 100: `982 tests run: 979 passed, 3 failed`. The 3 are the same
UI cases: `ui/dist/index.html: No such file or directory ... the UI is built before cargo` and
`ui/dist-panel/panel.html was not built`. They come from this worktree, which has no UI build. They
are not findings.

## 4. Findings

| # | file:line | finding | verdict | origin | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-host/src/host/component.rs:956 (`replay_unsent`), measured at adversary_w54_u3.rs:74 | A served run on a `--state` directory whose store holds a delivery cursor delivers its envelopes in process and never moves the cursor. The next `run --component --state` replays every event the served run committed, and each bound `at_least_once` command runs again. This is the duplicate D4 prevents for a store without a cursor, and it breaks D3's definition of the cursor. Fix: a served run that opens a store holding a cursor saves its head as the cursor once its in-process deliveries settle. Or the split start treats events written by a served run as delivered. | NEEDS-CHANGE | introduced | The same directory layout serves both runs: the unit's own D4 case runs served and then split on one directory, and the docs name a served run's store (`components-and-bindings.md`). Measured: KeepCopy ran 2, expected 1. |
| F2 | crates/spindle-kernel/src/state_move.rs:8, :528-560 | `state move` copies every event as is, including the `spindle:log delivered` marks. Each mark holds a SQLite feed position, while "the feed's positions are new" in PostgreSQL. So after a move the cursor names a position in a different numbering. A target that already holds a record of the specification, or that shares its sequence, puts the cursor too low: acknowledged events are replayed. A move into a lower numbering would skip unsent ones. The module doc's "Spindle reads none of them" is now false for this cursor too; the egress cursor had the same problem before. | CONFIRMED (by reading; needs the PostgreSQL lane to run) | introduced | `b10x-spindle state move` on a directory a `run --component --state` wrote, then `run --component` bound to postgres |
| F3 | crates/spindle-host/src/host/component.rs:952-994 | The replay stages every page, then settles the whole backlog under one settle bound and saves the cursor only at the end. If the peer cannot run the backlog within `settle_within`, start fails every time (exit 1), and each attempt sends the whole backlog again. | INFEASIBLE (needs a backlog larger than the peer runs within the bound; each failed call adds one event per bound) | introduced | A peer down for a long time while the sender keeps taking requests |

## 5. Attacked, not broken

- `at_most_once` delivered twice: restage filters `AtLeastOnce` (endpoint.rs `restage`), and the unit's case 2 covers it.
- A crash between send and cursor save: allowed at-least-once duplicates. The save runs right after `settle_links` returns.
- Loss through a publish error after commit: `publish` errors only for NotPublished or NotConnected, and neither happens on a linked host.
- A store with no cursor (D4): saves the head at the first start. The unit's case covers it.
- Reserved-stream skip: no entity or event stream type can hold a colon, so no user stream matches `spindle:log`. `published` still reads back (`stream != PUBLISHED`).
- State lock: a held directory is refused (unit case). Two components on one directory are refused as well, which is consistent with "locked as a served run locks".
- Restart of only one process (D5): the peer exits 1 (unit case 3). Paging: `whole = page.len() < PAGE` matches `groups_after`, which returns whole groups.
- An off-by-one in `events_after(after)` is harmless: the head+1 position is always the cursor's own mark.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- The worktree's own `target/`, built by the runs (inside the worktree, listed for cleanup)

## 7. Findings block

```findings
- file: crates/spindle-host/src/host/component.rs
  line: 956
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a served run on a directory whose store holds a delivery cursor never moves it, so the next run --component replays and re-runs every at_least_once command the served run already delivered (KeepCopy ran 2, expected 1)
- file: crates/spindle-kernel/src/state_move.rs
  line: 8
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: state move copies the delivery cursor's SQLite feed position verbatim into PostgreSQL, whose feed positions are new, so the cursor names a position in another numbering
- file: crates/spindle-host/src/host/component.rs
  line: 952
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the replay settles the whole backlog under one settle bound and saves only at the end, so a backlog the peer cannot run within the bound fails every start and is resent each time
```
