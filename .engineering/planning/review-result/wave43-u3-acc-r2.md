---
format: aep.planning-md/3
id: review-result:wave43-u3-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 43 U3
relations:
- reviews: story:concurrent-reads-deadline-case-steady
revision: 1
---
Verdict: needs-revision (1 warning). Round-1 findings fixed except: the load line counted the unchanged case's failures without requiring one. Fixed: the unchanged case must fail at least once in 20 runs under the load, raised from 8 copies until it does. Note taken: the case also asserts that at least one block ran.
