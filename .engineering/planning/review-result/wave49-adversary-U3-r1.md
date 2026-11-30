---
format: aep.planning-md/3
id: review-result:wave49-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 49 U3
relations:
- reviews: story:value-source-through-a-stored-reference
revision: 1
---
U3 adversary round 1 (value-source-through-a-stored-reference), cases at 1a38cf2f7 on adv/w49-u3: CONFIRMED, nothing introduced by U3.
Green against ESS's interpreter on memory and SQLite: optional references from input, an upsert, reads listed before the change of the reference, a target changed in the same outcome, the subject's identity as the reference.
W1 warning, pre-existing at 6f5c8f7c6, execute.rs:1971-1986: an update whose sets: writes the subject's identity leaves the row under the old identity. Filed as a draft; its two cases stay on adv/w49-u3.
N1 note, introduced, status.rs:280: the status row's evidence did not exercise the subject read.
