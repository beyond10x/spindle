---
format: aep.planning-md/3
id: review-result:wave42-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 42
relations:
- reviews: story:view-read-families
- reviews: story:firecracker-vm-cases-measured
revision: 1
---
needs-revision (1 blocker, 2 warnings)
- B firecracker-vm-cases-measured :28: check:vm must depend on vm:firecracker and set SPINDLE_FIRECRACKER and SPINDLE_FIRECRACKER_KERNEL itself (as SPINDLE_GUEST_BIN_DIR); the job runs task check:vm alone; the fetch stays a step before the test step.
- W firecracker-vm-cases-measured :51: the two sha256 pins live in the file vm:firecracker reads, one source.
- W view-read-families :163: frame.rs:26-41 sizing gains one histogram and three counters per view; say the note gains the term and the assert still holds.
Held: no wire change for the frame format; each read recorded once (host.rs:2530, reader.rs:362, :401, router.rs:310,332, host.rs:1843).
