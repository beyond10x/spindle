---
format: aep.planning-md/3
id: review-result:wave39-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 39 U1
relations:
- reviews: story:process-tests-hold-their-ports
revision: 1
---
unit: story:process-tests-hold-their-ports; head 112b17fed plus 353422f36 (adv/w39-u1)
verdict: CONFIRMED
cases: executed 10→15, red 0
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 10 paths under <local path> (part 6)
needs-coordinator: none

## 1. diff --stat (353422f36 against 112b17fed)

 crates/spindle-cli/tests/spindle-cli/adversary_w39_u1.rs | 259 +++
 crates/spindle-cli/tests/spindle-cli/main.rs              |   1 +
Both are test files. No implementation path, and no line of processes.rs or adversary_processes2.rs, is touched.

## 2. Cases added (crates/spindle-cli/tests/spindle-cli/adversary_w39_u1.rs)

None starts a process or opens a port. Each runs in under 0.3 s.
- the_slow_clock_match_leaves_half_its_bound_for_a_loaded_host: the ticks of a match to 1, played in one process, at --speed 10 take at most half of MATCH_WITHIN 40 s. GREEN.
- the_three_process_match_leaves_half_its_bound_for_a_loaded_host: the same at --speed 50. GREEN.
- every_case_of_the_two_files_is_seen_by_their_scans: the count of `#[test]` lines equals the count of cases the unit's scans find. A mutant built inside the case (`#[test]\n#[ignore]\nfn` that calls plan with a port it lets go) is missed by the unit's scan and refused by this guard. GREEN.
- every_case_holds_its_ports_until_it_ends: every `ports(` call is bound by `let ports =`, and the caller of `three` keeps the Ports it gets back. Mutants: `let listen = ports(..).addresses[0];` in the refusal case still passes the unit's structural test (the case still names itself and calls .launch), and this guard refuses it. `let (_, mut table, ..) = three(` is refused too. GREEN.
- every_case_of_processes_rs_that_builds_a_plan_is_listed: a case that builds a plan and is not in CASES is refused. Mutant: a case that goes through a helper with no `.launch(` in its body passes the unit's scan and is refused here. GREEN.
First run of the new cases (run1.log): every_case_of_the_two_files_is_seen_by_their_scans was red with "processes.rs: 7 #[test] attributes, 6 cases scanned". That was my own counting error: the literal "#[test]" inside the scan string was counted. I fixed the case to count `#[test]` lines; it is not a finding. Runs 2 and 3: 5/5 passed.

## 3. Suite run (after the cases existed)
uptime 03:50:11, load average 6.05
`cargo nextest run -p spindle-cli --test spindle-cli --final-status-level all -E 'test(/^processes::/) or test(/^adversary_processes2::/) or test(/^adversary_w39_u1::/)'`
15 tests run: 15 passed, exit 0. Slowest: adversary_processes2::three_processes_print_every_tick_one_process_plays_on_a_slow_clock 1.222 s; processes::a_component_process_reports_telemetry_when_given_an_endpoint 1.053 s; all others under 0.32 s. No case is over 5 s.
Before count: the stress runs with my module deselected ran 10 tests per iteration.
Stress: two concurrent `--stress-count 15` runs of the unit's 10 cases (stress.sh), so the same case ran at the same time on the same host. 30 iterations, all passed, 18.3 s each, exit 0 for both.

## 4. Findings (they cover 112b17fed)
F1 processes.rs:158. category mutant, note, CONFIRMED, introduced. The structural test counts a case as one that hands a child a port only when its body contains `.launch(`. A case that reaches the launcher through a helper, or through Command with SPINDLE_LISTEN, is not caught. Measured: the mutant assertion in every_case_of_processes_rs_that_builds_a_plan_is_listed. What reaches it: no case today. The helper shape is the one adversary_processes2 uses (`three`, `Proc::spawn`).
F2 processes.rs:153 and adversary_processes2.rs:257. category mutant, note, CONFIRMED, introduced. Both scans split on "#[test]\nfn ", so a case with a second attribute is invisible to them: no CASES entry and no host check. Measured: the mutant assertion in every_case_of_the_two_files_is_seen_by_their_scans. What reaches it: no case today; `#[ignore]` or `#[cfg]` on a new case.
F3 processes.rs:148 (the structural test). category mutant, warning, CONFIRMED, introduced. No test fails when a case lets its hold go before the child binds, though that is the story's outcome. Examples: `ports(..).addresses[0]` on a temporary, or `let (_, ..) = three(`. Only the a_child_binds_* cases prove a hold, and only for their own ports. Measured: every_case_holds_its_ports_until_it_ends, with mutants of processes.rs:423-424 and adversary_processes2.rs:406. What reaches it: one edit of a case. Fix: the guard in adversary_w39_u1, or the same check in each file's structural test.
F4 adversary_processes2.rs:62. category boundary, note, INFEASIBLE, introduced. The compile-time sum counts REST_WITHIN once. read_message (:463-466) can block REST_WITHIN for the rest of the prefix and again for the body, and one more time per read syscall if the table sends a byte at a time. A read started at PLAYER_WITHIN gives 25 + 25 + 0.05 + 5 + 5 ≈ 60 s, which reaches the kill. What reaches it: only a table that stops partway through a message. Not shown to happen.

## 5. Attacked and not broken
- A port let go before the child binds: in the tree, every case binds its Ports until it ends. The telemetry stand-in table and the stand-in west are listeners held for the whole case. The telemetry endpoint is a Unix socket, not a port.
- Hosts shared: 127.53.0.n (adversary_processes), 127.53.2.n, 127.53.3.n, 127.54.35.n, and 127.53.1.8 used only as a connect target (spindle-host). There are no other 127.x hosts in crates except 127.4.5.6, 127.0.0.2 and 127.255.255.254, which are not in these ranges.
- Collisions between parallel nextest processes, and the same case run twice at once: 2×15 concurrent iterations passed.
- Compile-time sums against the actual sequential waits in processes.rs: match 40 + 2×5. Telemetry: connect, accept and frames under one 30 s deadline plus a 10 s read. The 5 s stop grace on the pass path still leaves the total under 60 s.
- Lowered bounds on a correct run: every case finishes in under 1.3 s at load average 6. The match clock at --speed 10 is far below 20 s.
- Behaviour still proved: the winner (Won state and a crossing in both directions), the refusal (exit code other than 0, both peers named, no view), and telemetry (the counter equals 1 in a frame).

## 6. Paths written outside the worktree
All under <local path> run1.log, run2.log, run3.log, suite.log, stress.sh, stress-a.log, stress-b.log, clippy.log, commit-msg.txt, U1-r1.md. Cargo wrote to slot's own target directory; CARGO_TARGET_DIR was not set.

## 7. Findings block
```findings
- file: crates/spindle-cli/tests/spindle-cli/processes.rs
  line: 158
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the structural test flags only cases whose body contains .launch(, so a case that launches through a helper or Command with SPINDLE_LISTEN escapes CASES
- file: crates/spindle-cli/tests/spindle-cli/processes.rs
  line: 153
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: both structural scans split on "#[test]\nfn " and miss a case with a second attribute (same at adversary_processes2.rs:257)
- file: crates/spindle-cli/tests/spindle-cli/processes.rs
  line: 148
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: no test fails when a case drops its Ports before the child binds (a temporary ports(..).addresses[0] or let (_, ..) = three(), the story's own outcome
- file: crates/spindle-cli/tests/spindle-cli/adversary_processes2.rs
  line: 62
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the compile-time sum counts REST_WITHIN once while read_message can block it for the prefix and again for the body, reaching the 60 s kill against a stalled table
```
