---
format: aep.planning-md/3
id: story:control-test-deadlines-under-the-kill
kind: story
status: implemented
title: A slow control start fails with its own message before the 60 s kill
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: crates/spindle-control/src/bin/spindle-control-fixture.rs
- confidence: inferred
  path: crates/spindle-control/src/control.rs
- confidence: inferred
  path: crates/spindle-control/tests/spindle-control/adversary_control.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/control.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/deadline.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/main.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-28T23:50:42Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

A control test whose instances come up slowly fails with its own message, naming the step and the
instance states it saw, before nextest kills it at 60 s. The cause of the slow start seen on CI on
2026-11-28 is found and fixed, or recorded with the measurement that bounds it.

## Why

On 2026-11-28 the Gate of `main` at fc276eb3 (run 46163083185, attempt 1) ended red: nextest killed
`spindle-control control::a_view_is_answered_through_the_instance_ingress` at 60.007 s. It was
marked slow at 30 s and terminated at 60 s; its captured output holds only `running 1 test`. The
rerun of the same commit passed, and the release of 0.28.0 waited on that rerun.

The test file's own deadlines cannot fire before the kill:
`crates/spindle-control/tests/spindle-control/control.rs` sets `STARTUP` to 60 s and `ANSWER` to
10 s, and uses `STARTUP` in 7 places, some of them one after another in a single test
(`until_every_instance_is`, then the ingress loop). `.config/nextest.toml` kills a test at 60 s
(`slow-timeout = { period = "30s", terminate-after = 2 }`). A slow start therefore ends as a bare
TIMEOUT with no assertion message, and the log does not say which step waited.

## Acceptance

- In `control.rs` and `adversary_control.rs`, every wait of a test reads one deadline made at the
  test's start, and each request's read timeout is clipped to the time left; the deadline plus the
  largest overshoot of one step is below 60 s, so the test's own assertion fires first. A test (or a
  const assertion) named `no_control_test_waits_past_the_kill` holds that bound.
- With the instance start delayed past a short deadline in a test double (a fixture setting that
  delays the ingress bind), the test fails within 5 s with a message naming the step, `pad-0`'s
  state from `/api/deployment` and the end of its console log, not a nextest TIMEOUT.
- The port-race hypothesis of `## Measured when scoped` is tested by a test that forces the
  collision: a listener is bound on the address the control process reports for `pad-0`'s ingress
  before the fixture binds it. Today the forced collision fails the deployment (`pad-0` exits on
  `AddrInUse` and shows `Exited`), so the test asserts that this fails within the budget with a
  message naming the exit and the bind error, and `## Notes` records the forced run. Fixing the race
  is `story:control-binds-instance-listeners` (amended 2026-11-28, see `## Notes`).
- No test is added to the PostgreSQL lane; each test ends within 60 s; `.config/nextest.toml` is
  unchanged.

## Measured when scoped

Read on 2026-11-28 from the Gate logs of 14 runs on `main` (46183812858, 46176586871, 46175527909,
46161637007, 46153607043, 46149156929, 46142359420, 46127592566, 46126561902, 46099271892,
46093637841, 46046198780, 46038775312, 46003449917): `a_view_is_answered_through_the_instance_ingress`
took 0.053 to 0.320 s. In run 46163083185, attempt 1 (job 141034523508), it was killed at 60.007 s
while the other control tests took 1.07 to 4.13 s. Neither the test nor the fixture logs the instance
start time; the per-test duration bounds it from above.

Worst-case waits per test today, each blocking step at its full bound (`STARTUP` 60 s, `ANSWER`
10 s): `a_view_is_answered_through_the_instance_ingress` 220 s; `a_state_change_is_streamed` 81 s;
`the_deployment_answer_validates_against_its_schema` and
`the_stream_carries_one_sample_per_instance_per_period` about 70 s; the two refusal tests 60 s; in
`adversary_control.rs` two ingress tests 160 s and one frame test 73.1 s.

`Running` is set when the process is spawned (`crates/spindle-control/src/control.rs:577`), so
`until_every_instance_is(.., "Running")` passes on its first poll unless the launch failed; the wait
for readiness is the ingress loop. `free_address` (`crates/spindle-control/src/control.rs:158`) binds
port 0 and drops the listener, so with 8 test threads another test can bind that port first.

## Scope

- `crates/spindle-control/tests/spindle-control/control.rs` (cited): `STARTUP`, `ANSWER`,
  `until_every_instance_is`, `Stream::open`, `Stream::next`, `request`, the ingress loop.
- `crates/spindle-control/tests/spindle-control/adversary_control.rs` (inferred): the same constants
  and loops.
- `crates/spindle-control/src/bin/spindle-control-fixture.rs` (inferred): a `start_after_ms`
  setting beside `exit_after_ms`, read from `SPINDLE_SETTING_*`.
- `crates/spindle-control/src/control.rs` (inferred): `free_address`, and the seam that lets a test
  bind the returned address before the fixture does, if the test file cannot do it alone; if the
  port race is the cause, `CHANGELOG.md` (`Fixed`) too.

## Decided when scoped

- D1: `adversary_control.rs` is in scope; its tests are control tests under the same 60 s kill.
- D2: one budget per test, 45 s, with startup waits at most 25 s and each request at most 10 s,
  clipped to the time left; the 60 s kill stays.

## Notes

Filed as a backlog draft from a finding while releasing 0.28.0. Taken into wave 36 as a test-budget
fix under the host operator's standing rule (budget fixes first).

Amended on 2026-11-28 by the coordinator, after the unit's forced run: a listener bound on the
address the control process reported for `pad-0`'s ingress, during a 1 s `start_after_ms` delay,
made `pad-0` exit on `AddrInUse` (code 98) and show `Exited`; the ingress never answered, which is
the symptom of the 60.007 s kill in run 46163083185 (1 forced run plus 10 runs of
`a_taken_ingress_address_fails_naming_the_exit_and_the_bind`, `Exited` every time). The race is a
possible cause and is not ruled out. A fix that survives a forced collision has the control process
bind each ingress and link listener itself and hand the open socket to the instance; that crosses
`spindle-target`, `spindle-ingress`, `spindle-cli` and the fixture and changes how the control
process and its instances fit together, so it left this story for
`story:control-binds-instance-listeners` (backlog draft). Within this story, the forced collision
now fails within 3.1 s naming the exit and the bind error, under the 45 s budget.

## Delivered

Wave 36, unit U1, merged into wave/36 at 98f48842 (unit f4143d2b, round 2 fc570ef2); adversary round 1 found an unbounded telemetry connect and three weakened checks, all fixed in round 2.

Changed from the plan, by the coordinator during the wave:

- The port race is reproduced, not fixed: a forced collision on `pad-0`'s ingress address makes it exit on `AddrInUse`, and the test asserts a named failure within 3.1 s. The fix (the control process binds each listener and hands the socket over) is `story:control-binds-instance-listeners`, a backlog draft.
- In 2 of 100 suite runs `pad-0` exited at startup with "Peer shelf closed before the run ended"; recorded under the same backlog story. The failure message now lists every instance's state and console.
- `TEARDOWN` is asserted against the launcher's grace times the instance count; the source scan for unbounded waits holds 16 forms.
- 30 tests (24 before), 10 of 10 suite runs green in 4.07 to 4.18 s; no test over 5 s.
