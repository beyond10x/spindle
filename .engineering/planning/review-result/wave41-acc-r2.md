---
format: aep.planning-md/3
id: review-result:wave41-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 41
relations:
- reviews: story:qemu-console-helper-built-once
- reviews: story:qemu-network-isolation-case-fast
- reviews: story:vm-tests-under-the-runner-budget
- reviews: story:admission-durations
revision: 1
---
needs-revision (1 warning)

Round 1 findings fixed: the network-isolation bound is one (under 15 s from the test's start, boot included); the hang is a 600 s sleep in the test body; every admission sample must be above 0; the frame story left the wave; the exchange --timeout 600 waits are named and grepped.
- W vm-tests-under-the-runner-budget :99: the Outcome bounds the sum of a test's waits, but the acceptance checks single constants; the orphan test (adversary.rs:408, :422, :428) could total 67 s and pass. Fixed in 3f411d0f6 with a per-test table of waits and sums.
- note: Value::Seconds holds whole microseconds (metrics.rs:338); fixed in 3f411d0f6 with a note.
