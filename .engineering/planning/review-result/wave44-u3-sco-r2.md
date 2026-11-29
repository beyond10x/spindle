---
format: aep.planning-md/3
id: review-result:wave44-u3-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Verdict: approve.

Round 1 warning fixed: D5, an acceptance line and the Scope entry take guest_lines. Every item traces to the wave page or the Why section; 5 promises each have an acceptance line.

Note: the Scope citation lists the definitions of facts and assert_guest_resources; the direct callers of guest_lines are microvm.rs:224, :316, :320, :422.
