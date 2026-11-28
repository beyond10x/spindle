---
format: aep.planning-md/3
id: review-result:wave36-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 36
relations:
- reviews: story:control-test-deadlines-under-the-kill
- reviews: story:toolchain-install
- reviews: story:paused-leader-answer-steady
revision: 1
---
needs-revision

Plan critic (scope), round 1, on wave 36 at `wave/36` ed41c67e. Findings on U2 and U3.

- story:toolchain-install — the requester's D1 says `install` also reads the pin, and no acceptance line checks it: `install` with no `<version>` installs the pinned one, and with a `<version>` installs that one. — .engineering/planning/story/toolchain-install.md:81
- story:paused-leader-answer-steady — the Outcome promises `503` on both the terminate and the idle-timeout path, and the acceptance checks only the first. `postgres::replicas::a_leader_paused_inside_a_write_is_taken_over_whole_within_the_lease_and_the_idle_timeout` asserts `503` on the idle-timeout path; cite it, unchanged, as the check. — .engineering/planning/story/paused-leader-answer-steady.md:21

```findings
- file: .engineering/planning/story/toolchain-install.md
  line: 81
  category: scope
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: 'D1 says install reads the pin; no acceptance line checks install with and without a version'
- file: .engineering/planning/story/paused-leader-answer-steady.md
  line: 21
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: 'the idle-timeout path promised by the Outcome has no acceptance line; cite the replicas test as the check'
```
