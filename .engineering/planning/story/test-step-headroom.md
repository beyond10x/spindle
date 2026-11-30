---
format: aep.planning-md/3
id: story:test-step-headroom
kind: story
status: draft
title: The Gate's workspace test step keeps 30 s of headroom under its 120 s budget
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
revision: 1
---
## Outcome

The Gate's workspace test step (`test.workspace.step_ms`) keeps at least 30 s of headroom under its 120 s step budget on every CI runner. On 2026-11-30 the step measured 75.1-100.6 s over the six Gate attempts of pull request 149 (run 46411284396) and 103.0 s on attempt 1 of pull request 146, so a slow runner leaves 17-20 s. The step's fastest runs sum the 2680 tests of the seed to 571-580 s of test time; the tests added since add 13.4-14.3 s.

## Acceptance

- On 20 Gate attempts of one commit, the step's slowest `within:` line reads at most 90 s of 120 s.
- No test of the workspace step runs over 5 s on CI; the ten slowest tests the step prints are each named with their time in the report.
- The band of `test.workspace.step_ms` is set by `spindle-kpi reband` or `seed` from the same 20 attempts, and the step's 120 s budget and the 60 s per-test bound are unchanged.

## Scope

- The ten slowest tests the Gate's step prints (`scripts/within.sh` output in the Gate log) and the test files that hold them.
- `kpi/baseline/test.json` (`test.workspace.step_ms`).
