---
format: aep.planning-md/3
id: review-result:wave44-u3-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Verdict: needs-revision (3 warnings). Round 1: 4 of 4 fixed.

1. Warning. The nested case has no input and its oracle cannot fail; under D1's literal rule exit code=0[ A] net eth + [ B] x\n + 5\n reads 5. Pick one order (inner first) and give input and exact value.
2. Warning. Raw-first returns an earlier report-shaped guest line (guest| summary: spindle-init: exit code=7) when the real report is cut; run the cleaned pass first or name the limit.
3. Warning. D2 does not say whether the Firecracker parse is raw-first, nor its name and visibility for crates/spindle-firecracker/tests.
