---
format: aep.planning-md/3
id: review-result:wave50-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 50 U1
relations:
- reviews: story:run-reads-cloudspec-events-environment
revision: 1
---
U1 adversary round 1 (run-reads-cloudspec-events-environment), cases at 807eceb3c on adv/w50-u1: INFEASIBLE (no blocker), 2 red

unit: story:run-reads-cloudspec-events-environment at acb517f21 (base 5a7e689e5); cases at 807eceb3c on adv/w50-u1
verdict: INFEASIBLE
cases: executed 47→49, red 2
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 4 paths (part 6)
needs-coordinator: none

1. git --no-pager diff --stat acb517f21..807eceb3c
 .../tests/spindle-cli/adversary_w50_u1.rs          | 176 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 2 files changed, 177 insertions(+)
Test files only.

2. Cases (crates/spindle-cli/tests/spindle-cli/adversary_w50_u1.rs), red now. Run alone first:
`cargo nextest run --locked -p spindle-cli --test spindle-cli -E 'test(adversary_w50_u1::)'`, exit 100:
- an_empty_state_directory_keeps_no_state_in_the_working_directory: served sqlite run, cwd a scratch dir,
  CLOUDSPEC_ESS_STATE_DIR="" only; asserts the cwd stays empty (whether the run refuses with exit 2 or ignores it).
    assertion `left == right` failed: an empty CLOUDSPEC_ESS_STATE_DIR kept the run's state in its working directory
      left: ["board.sqlite", "ledger.sqlite", "spindle.lock"]
     right: []
- a_star_beside_an_unpublished_event_exits_3: CLOUDSPEC_ESS_EVENTS="*,tasks.board.Nothing"; asserts exit 3 naming the event.
    panicked at adversary_w50_u1.rs:169:13: run listened with tasks.board.Nothing in CLOUDSPEC_ESS_EVENTS beside *

3. Suite, after the cases existed:
`cargo nextest run --locked -p spindle-cli -E 'test(cloudspec_events::) | test(cloudspec_environment::) | test(adversary_w50_u1::) | test(cloudspec::tests::) | test(egress::)'`
  Starting 49 tests across 3 binaries (1037 tests skipped)
  Summary [10.518s] 49 tests run: 47 passed, 2 failed, 1037 skipped
  exit 100. The 47 passing are the unit's and existing cases (my two deselected = 47). Slowest new case 0.114 s.

4. Findings
| id | file:line | category | severity | verdict | origin | case |
|---|---|---|---|---|---|---|
| A1 | crates/spindle-cli/src/cloudspec.rs:334 | boundary | warning | INFEASIBLE | introduced | an_empty_state_directory_keeps_no_state_in_the_working_directory |
| A2 | crates/spindle-cli/src/cloudspec.rs:208 | boundary | note | INFEASIBLE | introduced | a_star_beside_an_unpublished_event_exits_3 |

A1. `state_dir = set.remove(STATE_DIR).map(PathBuf::from)` takes "" as a directory; serve.rs:366 `create_dir_all("")` is Ok and
the lock and every `<component>.sqlite` land in the process's working directory. `--state ""` is refused by clap (PathBuf parser),
so the variable does not behave "as --state would" (D1/D4). What reaches it: cloudspec always writes `/var/lib/cloudspec/state`
(cloudspec generate/ess.rs:88); only a hand-edited manifest with `value: ""`. In a pod the cwd is the image root, off the claim,
so state silently stops surviving restarts and egress re-posts from 0. Fix named, not applied: treat an empty value as a refusal
(exit 2, naming the variable) or as unset.
A2. `names.contains(&"*")` turns any list holding `*` into Events::Every and drops the other names unchecked, so D2's exit 3 for an
unpublished name does not fire. What reaches it: nothing found; cloudspec writes `*` alone or a list of distinct qualified names
(generate/ess.rs:1001-1034). Fix named: refuse `*` beside a name (exit 2) or resolve the named ones too.

5. Attacked, not broken: consumer `a-b` vs `a_b` (pattern refuses `_`); suffix collisions between consumers (URL/EVENTS/TIMEOUT_MS
end in distinct letters, none possible); case (`Audit` refused); single vs listed call names (distinct, both forms together exit 2);
per-consumer lanes and cursors (lane and cursor keyed per component and call, egress.rs:212, :342, :431); whitespace (EVENTS trimmed,
CONSUMERS refused, per pattern); empty URL/EVENTS/CONSUMERS/TIMEOUT_MS (exit 1/2/2/2); `*` on memory (exit 3 per D2); userinfo and
off-loopback URL (Call::new refusal reworded with the variable, value not printed); --state vs variable (warns, --state wins);
document [egress] beside a consumer (D5); deploy's instances (spindle-target process.rs:340 strips every CLOUDSPEC_ESS_*); the
Taskfile's three lanes and the gate-scripts stub case (15 stubs, each red); --stdin/--scenario/--component conflicts (exit 2).

6. Paths written outside the worktree:
<local path>
<local path>
<local path>
<local path> (this review)
No base or mutant copy made.

7.
```findings
- file: crates/spindle-cli/src/cloudspec.rs
  line: 334
  category: boundary
  severity: warning
  verdict: INFEASIBLE
  origin: introduced
  message: an empty CLOUDSPEC_ESS_STATE_DIR is taken as the directory "" and the served run keeps spindle.lock and its SQLite files in its working directory, where --state "" is refused
- file: crates/spindle-cli/src/cloudspec.rs
  line: 208
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a CLOUDSPEC_ESS_EVENTS list holding * beside a name no component publishes is read as * and serves instead of exiting 3
```
