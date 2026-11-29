---
format: aep.planning-md/3
id: review-result:wave45-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 45
relations:
- reviews: story:queue-families
- reviews: story:run-one-component
revision: 1
---
Verdict: needs-revision (1 blocker, 2 warnings).

1. Blocker. epic:split-run :24 assumes timers run in component processes; run-one-component D1 hands periodic bindings to a later story that does not exist, and story:deploy-launches-any-model would swap play --component (which starts periodic bindings, component.rs:194-195) for run --component (which starts none) without recording the loss. Needs a story row or a Not-in-this-epic line.
2. Warning. epic:runtime-observability-depth :18-21, :28-29 promises queue families on the control process of deploy; queue-families D7 hands it to a later story that does not exist. Needs a story beside story:control-process-metrics or an exclusion.
3. Warning. queue-families: no process serving /__spindle/metrics starts a periodic binding (cli.rs:669-670, and run --component under run-one-component D1), so spindle_timer_pending_ticks is never written outside its unit test; the story must say so.

Reach beyond the epics: none. Counts: observability step 5, 9 promises, 7 traced; split-run step 3, 5 promises, 3 traced fully.
