---
format: aep.planning-md/3
id: review-result:wave40-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: needs-revision

Findings:

- story:feed-turn-wait-under-long-hold (blocker): `each_question_inside_the_feed_wait_takes_a_turn_of_its_own` asks that the second reader's `events_head` answers before the first read returns. The `Withholding` stub holds the write back store-wide (`withheld` and `older` are shared flags, `sqlite.rs:3712-3720`, `:3953-3963`), so both reads wait for the same release at 500 ms, and which returns first is a race. On a correct change the check passes or fails by timing. It should name an ordering that holds every time, such as the second reader taking the turn and asking a question while the first read still waits, read from the stub's `asked` record (story :50-51).
- story:small-view-writer-test-within-lane-bound (warning): `too_few_commands_fail_naming_the_counts` gives both modes the same count (3 and 3) and does not check the deadline, so a message naming one count and no deadline passes it, although :42-43 asks for both counts and the deadline. `assert_not_paid_for` (`adversary_concurrent_reads.rs:315`) takes no deadline today (story :50-51).

Round 1 findings: both U6 blockers fixed (one 8 s deadline covers the reset of 200 loans and the blocks; `the_blocks_stop_at_their_deadline` added, 80 commands matching `BLOCKS` = 8 and `BLOCK` = 5 at `adversary_concurrent_reads.rs:241-243`; the 10 runs labelled a measurement at the wave gate). U6's minimum fixed in part (`MIN_COMMANDS` = 10, fail not skip; its test is the second finding). U1's turn-per-question test added (its second half is the first finding). U2 fixed (the test names its subprocess case, is not ignored, and the binaries are looked up before the KVM checks; `static_build.rs:47` reads `CARGO` at runtime). U5 fixed (the two `Taskfile.yml:319-330` tasks exist; `the_model_counts_the_families_it_specifies` fails before the change, 18 in the sentence against 21 in `families.json`).

No findings on qemu-tcp, kernel-single-backend, vm-guest or request-labels.

Not established: how a `Withholding` log gets a `SharedReading` (its `reading()` returns `None`, `sqlite.rs:3975`); whether the stub's single-thread runtime takes two `block_on` calls at once. Outside this lane: the pool time of U3's 20 runs of `check:vm`.
