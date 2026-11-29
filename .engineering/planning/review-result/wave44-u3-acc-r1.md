---
format: aep.planning-md/3
id: review-result:wave44-u3-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Verdict: needs-revision (2 blockers, 2 warnings).

1. Blocker. The Firecracker line points at FirecrackerVm::guest_status, which reads a launched VM's console (a Child and an Arc<Namespace>); no pure function of &str is named, so it cannot be a test without a VM (spindle-firecracker lib.rs:468-481, :551-557).
2. Blocker. a_prefix_cut_by_a_kernel_record_reads_whole does not follow from D1: removal starts at the report's start, found by rfind(EXIT_REPORT) on raw text that holds no complete prefix (spindle-qemu lib.rs:587).
3. Warning. The cases use [    6.0], but D1 says <seconds>.<micros>; one fraction digit is not said to count.
4. Warning. text_that_is_no_kernel_record_reads_no_exit gives 'code=zero' and 'code=0 junk' without the prefix and without a '[', so it shows nothing about kept non-record text.
