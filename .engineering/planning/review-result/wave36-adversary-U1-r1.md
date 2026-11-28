---
format: aep.planning-md/3
id: review-result:wave36-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 36 U1
relations:
- reviews: story:control-test-deadlines-under-the-kill
revision: 1
---
unit: story:control-test-deadlines-under-the-kill; head f4143d2b5 plus your commit 1b919415c (branch adv/w36-u1)
verdict: CONFIRMED
cases: executed 16→17, red 1
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory (<local path> assigned scratch)
needs-coordinator: none

## 1. Diff stat (worktree, 1b919415c against f4143d2b5)

 .../tests/spindle-control/adversary_w36_u1.rs      | 48 ++++++++++++++++++++++
 .../spindle-control/tests/spindle-control/main.rs  |  1 +
 2 files changed, 49 insertions(+)

Test files only. No implementation file touched.

## 2. Case added

crates/spindle-control/tests/spindle-control/adversary_w36_u1.rs:
`every_wait_of_a_control_test_reads_its_deadline_whatever_its_spelling` scans control.rs and
adversary_control.rs for wait spellings the `UNBOUNDED` list of
`no_control_test_waits_past_the_kill` (deadline.rs:186-193) does not name: `UnixStream::connect`,
`sleep(`, `.recv()`, `recv_timeout(`, `.join()`, `.wait(`, `read_line(`, `read_exact(`,
`.accept()`, `.incoming()`. Red now.

Run alone (first run of anything), verbatim:

    cargo nextest run --locked -p spindle-control --test spindle-control --no-fail-fast \
      -E 'test(=adversary_w36_u1::every_wait_of_a_control_test_reads_its_deadline_whatever_its_spelling)'
        FAIL [   0.007s] (1/1) spindle-control::spindle-control adversary_w36_u1::every_wait_of_a_control_test_reads_its_deadline_whatever_its_spelling
    thread '...' panicked at crates/spindle-control/tests/spindle-control/adversary_w36_u1.rs:42:5:
    these lines wait without reading the test's deadline, and no_control_test_waits_past_the_kill passes them:
    adversary_control.rs:180: let mut forger = UnixStream::connect(&socket).expect("the telemetry socket accepts");
         Summary [   0.008s] 1 test run: 0 passed, 1 failed, 16 skipped
    error: test run failed

## 3. Suite runs (after the case existed)

a) 10 runs, 8 threads, through the cargo shim (slot):
   `cargo nextest run --locked -p spindle-control --test spindle-control --test-threads 8 --no-fail-fast`
   Every run: 17 run, 16 passed, 1 failed (only the case above), exit 100, wall 8.8-10.4 s.
   Slowest per test over 10 runs: a_state_change_is_streamed 4.12 s,
   a_frame_naming_another_instance... 3.15 s, a_taken_ingress_address... 3.14 s,
   a_late_ingress... 2.09 s, the rest < 0.6 s.
b) Load: 3 rounds of 4 concurrent copies (32 tests at once), my case deselected
   (`-E 'not test(~adversary_w36_u1)'`): 12 of 12 runs "16 tests run: 16 passed, 1 skipped",
   step 4.04-4.21 s. This is the `executed 16` count. No flake, no test over 5 s.

## 4. Findings

F1 deadline.rs:186 (guard) / adversary_control.rs:180 (the wait). CONFIRMED, introduced, warning.
  Measured: the case above, red. Acceptance bullet 1 says every wait of a test in these two files
  reads the one deadline; `UnixStream::connect` (and the `writeln!` after it, no write timeout)
  does not, and the source scan passes it because it lists six spellings only (it also passes
  `use std::thread::sleep; sleep(..)`, `.recv()`, `.join()`, `Child::wait`, `read_line`).
  The line itself predates the unit; the unmet acceptance bullet and the blind guard are the unit's.
  What reaches a hang: nothing found. A Unix connect blocks only on a full backlog, and the
  collector accepts in a 10 ms loop (src/collect.rs:114-131).
  Fix to name: bound that connect and write (e.g. a connect on a thread bounded by the deadline, or
  socket2 with a timeout, plus `set_write_timeout`), and add the missed spellings to `UNBOUNDED`.

F2 control.rs:205-209, 276. CONFIRMED, introduced, note. Weakened assertion: the old
  `until_every_instance_is` did `.as_array().expect("instances")`; `states()` now does
  `unwrap_or_default()`, so an answer without an `instances` array counts as "every instance is
  Running". Reached only by a defective server; schema test (control.rs:482) still catches it there,
  the ingress and adversary tests do not.

F3 deadline.rs:108-110 via control.rs:140. CONFIRMED, introduced, note. Weakened assertion: the old
  control.rs `request` did `read_to_end(..).expect("the answer is read")`; `exchange` now accepts a
  reset after a partial answer as the whole answer, so the absence checks on bodies
  (control.rs:404-409, 452) pass on a truncated answer. Reached by: nothing found for the control
  server; the reset path is needed for the ingress refusing a body (adversary_control.rs).

F4 deadline.rs:21-23. CONFIRMED, introduced, note. Constant pin: `TEARDOWN` (10 s) restates the
  process launcher's 5 s grace (crates/spindle-target/src/process.rs:73) times two instances, stopped
  one after another (src/control.rs:601-604). `no_control_test_waits_past_the_kill` reads neither,
  so a larger grace or a third instance in a placement keeps it green while the 12.02 s overshoot
  claim breaks. Today 45 + 12.02 = 57.02 s holds.

## 5. Attacked, not broken

- 12.02 s worst overrun: every connect/read in exchange and Lines is clipped to the step and test
  deadline; diagnosis has its own 2 s; teardown is 2 x 5 s grace; fixture dies on SIGTERM.
- start_after_ms in production: read only by src/bin/spindle-control-fixture.rs; no other reader.
- Weakened assertions in adversary_control.rs: none; reads are stricter than before.
- a_view / bare 401 / stream / state-change assertions: same as base.
- Flakiness: 22 runs (10 plain, 12 at 4x load), no flake.
- the_kill(): reads profile.default; the Gate and postgres profile inherit its slow-timeout.

## 6. Paths written outside the worktree

<local path> (case-a.log, ten-runs.sh,
loaded-runs.sh, commit-msg.txt, runs/ with run-1..10.log, junit-1..10.xml, summary.txt; loaded/ with
round-*-copy-*.log, summary.txt; this file U1-r1.md). Build output went to the worktree's target/.

## 7. Findings block

```findings
- file: crates/spindle-control/tests/spindle-control/deadline.rs
  line: 186
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the source scan lists six spellings and passes the unbounded UnixStream::connect at adversary_control.rs:180, so acceptance bullet 1 (every wait reads the deadline) is not met and the guard has blind spots
- file: crates/spindle-control/tests/spindle-control/control.rs
  line: 205
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: states() unwrap_or_default lets a deployment answer without an instances array pass until_every_instance_is, where the old helper expected the array
- file: crates/spindle-control/tests/spindle-control/deadline.rs
  line: 108
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: exchange accepts a reset after a partial answer as the whole answer, where the old control.rs request failed on a read error, making body absence checks vacuous on truncation
- file: crates/spindle-control/tests/spindle-control/deadline.rs
  line: 23
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: TEARDOWN pins the launcher's 5 s grace times two instances by hand and the bound test reads neither
```
