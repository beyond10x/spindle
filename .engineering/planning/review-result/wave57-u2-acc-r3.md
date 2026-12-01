---
format: aep.planning-md/3
id: review-result:wave57-u2-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
approve

The round 2 finding is fixed. Body lines 222-223 now hold two cases with one fault each: `adversary_retry_fifty_is_refused` (`--retry 50`) and `adversary_retry_max_time_1200_is_refused` (`--retry-max-time 1200`). Both match the "one fault, refused naming its `path:line`" rule at :215-216. A diff against `.r1` shows nothing else changed.

What I read: the same one ID, by diffing round 3 against `<local path>`. The rest of the body is the round 2 text I already checked against the tree at 5e8eac381.

What I could not establish: whether the runners' curl 8.5 and 8.7 write the same trace line for a failed `file://` source as the local curl 8.22. The body says this itself (:167-171) and leaves it to the CI run.

```findings
[]
```
