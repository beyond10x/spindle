---
format: aep.planning-md/3
id: review-result:wave42-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 42
relations:
- reviews: story:view-read-families
- reviews: story:firecracker-vm-cases-measured
revision: 1
---
needs-revision (2 blockers, 2 warnings)
- B view-read-families :117: every_view_read_is_timed runs on rally (no parameterised view), so a refused read is never shown timed.
- W view-read-families :85: no test that a NoView read adds to no series.
- B firecracker-vm-cases-measured :70: 'passes, or its failure is reported with its cause' cannot fail; name the consequence of a failing case.
- W firecracker-vm-cases-measured :82: status.md:39 (QEMU) and :61 (Rally) also say 'not in CI'.
