---
format: aep.planning-md/3
id: story:control-test-deadlines-under-the-kill
kind: story
status: draft
title: A slow control start fails with its own message before the 60 s kill
relations:
- serves: vision:spindle
revision: 1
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

- The sum of the deadlines one control test can wait through is below 60 s, so its own assertion
  fires first; a test in `control.rs` (or a const assertion) holds that bound.
- With the instance start delayed past the new bound in a test double, the test fails with a
  message naming the step and the instance states, not a nextest TIMEOUT.
- The slow start is diagnosed: the start time of the pad instance on CI is measured over at least
  10 Gate runs, and either its cause is fixed or the measurement is recorded here with the bound it
  supports.
- No test is added to the PostgreSQL lane; each test ends within 60 s.

## Notes

Filed as a backlog draft from a finding while releasing 0.28.0. It enters no wave until accepted.
