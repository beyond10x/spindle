---
format: aep.planning-md/3
id: review-result:wave44-u3-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Verdict: needs-revision (1 warning).

1. Warning. D5 excludes guest_lines because it reads no exit, but the PR 129 test reads guest_lines through assert_guest_resources (microvm.rs:578, :422), and init writes each guest line as two writes ('guest| ', then the line; init/guest.rs:146-147), so a kernel record can cut it the same way; D5 must take it or name the draft that does.

Firecracker widening: not extra scope, revision 1 asked it. BOOTED exclusion right. Parallel safety: no wave 45 unit touches spindle-qemu, spindle-firecracker or spindle-target.
