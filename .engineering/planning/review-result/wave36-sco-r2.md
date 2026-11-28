---
format: aep.planning-md/3
id: review-result:wave36-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 36
relations:
- reviews: story:control-test-deadlines-under-the-kill
- reviews: story:toolchain-install
- reviews: story:paused-leader-answer-steady
revision: 1
---
needs-revision

Plan critic (scope), round 2, on wave 36 at `wave/36` 22aacd1d. story:control-test-deadlines-under-the-kill and story:paused-leader-answer-steady approved.

- story:toolchain-install — the decisions D3 (pin file), D4 (cache directory) and D9 (`which` output) promise behaviour that no acceptance line checks. — .engineering/planning/story/toolchain-install.md:78

```findings
- file: .engineering/planning/story/toolchain-install.md
  line: 78
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'D3, D4 and D9 promise behaviour no acceptance line checks'
```
