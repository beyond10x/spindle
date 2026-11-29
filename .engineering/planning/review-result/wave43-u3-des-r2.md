---
format: aep.planning-md/3
id: review-result:wave43-u3-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 43 U3
relations:
- reviews: story:concurrent-reads-deadline-case-steady
revision: 1
---
Verdict: needs-revision (1 warning). Round-1 findings resolved except: D1 did not say the break at `:320` and the recorded start use one clock read; a pause between them could record a start after the deadline with no defect. Fixed: the recorded start is the one clock reading the `:320` test compared, taken once. Note: the mutant's 3.6 s against the old 3.7 s bound leaves 100 ms of headroom; the acceptance now reports that run beside the red one instead of requiring it.
