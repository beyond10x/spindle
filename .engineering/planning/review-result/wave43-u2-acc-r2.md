---
format: aep.planning-md/3
id: review-result:wave43-u2-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: needs-revision (2 blockers, 2 warnings). Round-1 findings settled.

1. Blocker. Acceptance 2 ("the server reads the caller's end of stream before `call` exits") races
   over loopback: the server's socket acknowledges the caller's end of stream inside the caller's
   own `shutdown`, so the order the test checks is not under the test's control.
2. Blocker. No acceptance turns red when `call` skips D2's wait for its own end of stream to be
   acknowledged; the VM checks pass on the base too.
3. Warning. Under D3, "the job's output lists the case among the skipped tests with its reason"
   cannot be checked: nextest prints no skip line at `check:vm`'s status level and a filtered test
   carries no ignore reason.
4. Warning. Acceptance 4 does not say the 20 runs are measured before D3's filter.
