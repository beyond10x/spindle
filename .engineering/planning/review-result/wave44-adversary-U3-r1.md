---
format: aep.planning-md/3
id: review-result:wave44-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 44 U3
relations:
- reviews: story:qemu-exit-report-interleaved
revision: 1
---
Adversary, round 1, on wave 44 U3 (story:qemu-exit-report-interleaved), at 5259be13f; cases at 7f1cb0594.

1. Blocker, introduced. crates/spindle-target/src/console.rs:67: two stamps in a guest line make a record whose line end an inner record removed run on and remove init's next report line, so report text the guest printed wins (reads code 7, init said 0). Red: a_guest_report_before_two_stamps_is_not_taken_for_the_init_report. Fixed in round 2: a record ends at the first line end after its start in the raw text.
2. Warning, introduced. Same cause: a guest line with two stamps removes init's whole report line, so a guest that exited 0 reads as no exit. Red: two_stamps_in_a_guest_line_do_not_swallow_the_init_report. Fixed in round 2.
3. Warning, introduced. One 1 MiB guest line of stamps took over 3 s to clean (records x length); QemuInstance::finish reads the whole console. Red: a_long_guest_line_of_stamps_is_read_in_linear_time. Fixed in round 2: one left-to-right pass.

Held: CRLF including a record between CR and LF; a record at the console's end without a line end; the cleaned-to-raw offset mapping (a panic after the report still reads as no exit); multi-byte UTF-8 next to a record; a digit cut by a record joins (code=1[...]\n0 reads 10). The Firecracker parse reads raw lines first and is not affected in the measured shape.
