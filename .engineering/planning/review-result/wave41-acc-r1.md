---
format: aep.planning-md/3
id: review-result:wave41-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 41
relations:
- reviews: story:qemu-console-helper-built-once
- reviews: story:qemu-network-isolation-case-fast
- reviews: story:vm-tests-under-the-runner-budget
- reviews: story:admission-durations
revision: 1
---
needs-revision (2 blockers, 2 warnings)
- B qemu-network-isolation-case-fast :43 vs :17: Outcome 10 s of boot, acceptance under 15 s; one bound with named start.
- B vm-tests-under-the-runner-budget :100: hang example sleep 600 ends on the test's own 55 s wait; name a hang with no test-side wait (sleep in the test body).
- W admission-durations :86: a gauge always 0 passes; require a sample > 0 or an injected clock.
- W telemetry-frame-capacity :85: largest-rally-frame test fills every histogram, which the omission cannot shrink; nothing shows a rally frame was over FRAME_LIMIT before or that omission makes it fit.
- note: firecracker adversary.rs:444,:523 exchange --timeout 600 guest-side waits not caught by the grep.
