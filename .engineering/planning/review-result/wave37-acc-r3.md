---
format: aep.planning-md/3
id: review-result:wave37-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 37
relations:
- reviews: story:tls-plain-request-test-steady
revision: 1
---
needs-revision

Round-2 findings 1 and 2 resolved. Blocker: the 400 mutant must read the request before answering, or its close can reset the connection and discard the 400 (line 37). Fixed in the commit that carries the approval record: the mutant reads the request through its blank line, then answers; no fourth round, under the cap of three.
