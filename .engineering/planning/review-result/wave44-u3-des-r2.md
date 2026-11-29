---
format: aep.planning-md/3
id: review-result:wave44-u3-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Verdict: needs-revision (6 warnings, no blocker). Round 1: 3 fixed, 1 half fixed.

1. Warning. The nested guarantee is false: code=1[A] x-[B] y\n5\n0\n reads 15. Give one input and its value.
2. Warning. Raw-first takes an earlier guest| report-shaped line when the real report is cut; take the report that starts later.
3. Warning. D2 does not say the Firecracker parse reads raw lines first.
4. Warning. Per-byte offsets cost 8 bytes per byte; use sparse segments and unit-test the offsets.
5. Warning. Put the function in a console module of spindle-target and update the crate description.
6. Warning. guest_lines: a lookalike guest| [ 1.123456] app glues guest| to the next line; state it.
