---
format: aep.planning-md/3
id: review-result:wave44-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (1 warning, no blocker). Round-1 findings 1-5 resolved.

1. story:control-binds-instance-listeners: the stored draft expects the rewritten test to show the
   deployment answering through `pad-0`'s own ingress despite the forced collision; the revised
   acceptance let the test pass on "either the bind fails or the deployment answers", and after
   the fix the bind always fails, so the answer was never checked. Fixed: in both cases the
   deployment answers through `pad-0`'s own ingress.

Promises traced: the stored draft 7, 6 traced plus the fixed one; the epic's slice for U2 4 of 4
(binding delivery, external answer, tick lag, the vocabulary). D5's extra `source` label takes
the values of `spindle.observe.AnswerSource` and so stays inside the vocabulary. Notes fixed in
the same pass: the stored Notes now say the story was taken into wave 44, and D7 names the wave 43
draft as the source of the dropped line.
