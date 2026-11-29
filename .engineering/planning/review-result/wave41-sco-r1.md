---
format: aep.planning-md/3
id: review-result:wave41-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 41
relations:
- reviews: story:qemu-console-helper-built-once
- reviews: story:qemu-network-isolation-case-fast
- reviews: story:vm-tests-under-the-runner-budget
- reviews: story:admission-durations
revision: 1
---
needs-revision (2 warnings)
- admission-durations: gauge vs the epic's 'duration histogram at every level' (epic :24-26); state the narrowing.
- telemetry-frame-capacity: decomposes the depth epic, but the epic promises nothing on frame size; make it informed_by.
VM stories clean.
