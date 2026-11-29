---
format: aep.planning-md/3
id: review-result:wave44-u3-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Verdict: needs-revision (1 blocker, 3 warnings).

1. Blocker. D1 finds the report in raw text and cleans from its start, so a cut prefix is never found; D1 must say where cleaning starts, without merging unprefixed Firecracker guest output (spindle-guest-init guest.rs:180-183) into the status line, which counts only at a line start (lib.rs:550-557).
2. Warning. The record pattern and [    6.0] samples are looser than the kernel's [%5lu.%06lu]; require six digits and keep [1.5] in guest output.
3. Warning. D3 needs a raw position for a report found only after cleaning; D2 must say the function returns the raw offsets.
4. Warning. Record order: a record cut by another can leave the outer tail on the report line; state the order and add a case.
