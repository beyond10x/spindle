---
format: aep.planning-md/3
id: review-result:wave36-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 36
relations:
- reviews: story:control-test-deadlines-under-the-kill
- reviews: story:toolchain-install
- reviews: story:paused-leader-answer-steady
revision: 1
---
needs-revision

Plan critic (acceptance), round 2, on wave 36 at `wave/36` 22aacd1d. story:paused-leader-answer-steady approved; warnings on the other two.

- story:control-test-deadlines-under-the-kill — the port-race bullet must branch on an observable: name the mechanism that forces the collision (for example a listener bound on the address `free_address` returned, before the fixture binds it); if the forced collision fails the deployment today (a hang or a wrong link), `free_address` is fixed and the test is green; otherwise `## Notes` records the forced run's result. Put the forcing seam's file in `## Scope`. — .engineering/planning/story/control-test-deadlines-under-the-kill.md:51
- story:toolchain-install — the line for a release before 0.29.0 does not name the asset whose bundle is missing. — .engineering/planning/story/toolchain-install.md:73
- story:toolchain-install — D3 (the pin file, found at or above the working directory), D4 (the cache directory's precedence) and D9 (`which` with neither pin nor argument, and whether the version is cached) have no acceptance line. — .engineering/planning/story/toolchain-install.md:78

```findings
- file: .engineering/planning/story/control-test-deadlines-under-the-kill.md
  line: 51
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the port-race bullet must name the forcing mechanism and branch on whether the forced collision fails the deployment today'
- file: .engineering/planning/story/toolchain-install.md
  line: 73
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the pre-0.29.0 line does not name the asset whose bundle is missing'
- file: .engineering/planning/story/toolchain-install.md
  line: 78
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'D3, D4 and D9 have no acceptance line'
```
