---
format: aep.planning-md/3
id: review-result:wave57-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
approve

Both round 1 findings are fixed:
- **Rally acceptance.** The new case `each_rally_process_answers_the_four_routes` checks all four routes on each of the three split rally processes, and checks that each topology holds only its own domain's commands (body :353-363). That matches epic :60-61.
- **Admission time.** Admission on a component host is now claimed in the Outcome (:30-32) and by D8 (:246-253), with `a_component_host_times_its_own_admission` (:416-423). That matches epic :26. It does not duplicate `story:admission-durations`, which covers the served run and excludes nothing about component hosts.

None of the revision's additions reach past the parent:
- the D8 change in `spindle-host`;
- the proxy-secret and flag-effect cases;
- the external-cause case on `audit`, which has no ingress.

**What I read:** the diff of the round 2 body against r0, plus `aep plan artifact show` on `story:admission-durations` and `story:trace-crosses-processes`. That adds to round 1's reads: the epic, the store draft, the graph and 4 related stories. I took 8 promises from the parent and all 8 are now traced to the body.

**What I could not establish:** the store does not yet hold the `story:trace-crosses-processes depends_on story:component-process-observe` edge. The body says the coordinator records it (:51-52), and that is the coordinator's write, not a scope defect. Out of my lane (acceptance): the times of the two rally cases are still unmeasured (:594-595).

```findings
[]
```
