---
format: aep.planning-md/3
id: review-result:wave36-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 36
relations:
- reviews: story:control-test-deadlines-under-the-kill
- reviews: story:toolchain-install
- reviews: story:paused-leader-answer-steady
revision: 1
---
needs-revision

Plan critic (acceptance), round 1, on wave 36 at `wave/36` ed41c67e.

- story:control-test-deadlines-under-the-kill — the third acceptance bullet's "or this story records the run that rules it out" names no observable outcome. Make the port-race hypothesis tested by a test that forces the collision (a port taken between `free_address` and the fixture's bind) and shows the fixture's failure named within the budget; if the race is the cause, `free_address` is fixed and that test is green; otherwise the story records the measured cause candidate and the bound that turns any future hang into a named failure. If `free_address` changes, `CHANGELOG.md` joins the scope. — .engineering/planning/story/control-test-deadlines-under-the-kill.md:41
- story:toolchain-install — the first acceptance bullet leaves out the cosign check. — .engineering/planning/story/toolchain-install.md:41
- story:toolchain-install — "fetches nothing" is not observable as written. — .engineering/planning/story/toolchain-install.md:43
- story:toolchain-install — "its exit code says so" gives no exit code for a release with no bundle. — .engineering/planning/story/toolchain-install.md:71
- story:toolchain-install — D5 (plain `http://` refused), D7 (no `cosign` on `PATH`) and D8 (`list` and `which` mark an unsigned release) have no acceptance line. — .engineering/planning/story/toolchain-install.md:112
- story:paused-leader-answer-steady — "the count before the change is recorded" has no before state that can be red: it needs a deterministic red reproduction or a measured failure rate above 0 before, and 0 of 30 after. — .engineering/planning/story/paused-leader-answer-steady.md:39
- story:paused-leader-answer-steady — the red test must be deterministic. — .engineering/planning/story/paused-leader-answer-steady.md:37
- story:paused-leader-answer-steady — the named cause has no recorded place. — .engineering/planning/story/paused-leader-answer-steady.md:35

```findings
- file: .engineering/planning/story/control-test-deadlines-under-the-kill.md
  line: 41
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: 'the port-race bullet''s "records the run that rules it out" has no observable outcome; force the collision in a test and name the result either way'
- file: .engineering/planning/story/toolchain-install.md
  line: 41
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the first acceptance bullet leaves out the cosign check'
- file: .engineering/planning/story/toolchain-install.md
  line: 43
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: '"fetches nothing" is not observable as written'
- file: .engineering/planning/story/toolchain-install.md
  line: 71
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: 'no exit code for a release with no bundle, before 0.29.0 or from 0.29.0'
- file: .engineering/planning/story/toolchain-install.md
  line: 112
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'D5, D7 and D8 have no acceptance line'
- file: .engineering/planning/story/paused-leader-answer-steady.md
  line: 39
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: 'no before state that can be red: a deterministic reproduction or a measured failure rate above 0'
- file: .engineering/planning/story/paused-leader-answer-steady.md
  line: 37
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the red test must be deterministic'
- file: .engineering/planning/story/paused-leader-answer-steady.md
  line: 35
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the named cause has no recorded place (commit body, story Notes)'
```
