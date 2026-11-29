---
format: aep.planning-md/3
id: review-result:wave43-u2-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: needs-revision (1 blocker, 1 warning). Round-2 findings 1, 2 and 4 resolved, 3 partly.

1. Blocker. D4's observable "one test fewer than the 75 of spindle#127's run" moves with the tests
   this story adds (two host tests, three unit tests). Fixed after the last round: under D4 the
   job's log names the case on no PASS, FAIL or SKIP line.
2. Warning. No acceptance ran a `call` whose close is not acknowledged, though D2 says it ends OK.
   Fixed: `probe::a_calling_probe_ends_ok_when_the_server_resets_after_its_reply` (the test server
   closes with `SO_LINGER` 0 after the reply; `call` prints the reply and a reason line and exits 0).

Round 3 was the last round; both fixes were made without a fourth.
