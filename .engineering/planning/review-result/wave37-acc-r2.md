---
format: aep.planning-md/3
id: review-result:wave37-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 37
relations:
- reviews: story:tls-plain-request-test-steady
revision: 1
---
needs-revision

Blocker: the rewrite joined five outcomes in one sentence (line 30). Blocker: the before-state was part of the change (an enlarged body) and named no byte count (line 31). Warning: with a large unread body a 400-answering mutant's answer can be lost to a reset (line 33). Fixed in round 3's text: four bullets, one outcome each, a deterministic reset case against the unchanged send, the request unchanged in size.
