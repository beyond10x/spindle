---
format: aep.planning-md/3
id: story:control-test-deadlines-under-the-kill
kind: story
status: active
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
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":7}}}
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
  collision: a listener is bound on the address `free_address` returned, before the fixture binds
  it, through a seam in `crates/spindle-control/src/control.rs` if one is needed (otherwise in the
  test file). The test branches on what the forced collision does to the deployment today:
  - if it fails the deployment (a hang, or an ingress or link to the wrong process), `free_address`
    is fixed so the same forced collision leaves the deployment answering through its own ingress,
    the test is green, and `CHANGELOG.md` gets a `Fixed` bullet;
  - otherwise the deployment answers despite the collision, and `## Notes` of this story records
    the forced run's result and the 45 s budget that turns any later hang into a named failure.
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
