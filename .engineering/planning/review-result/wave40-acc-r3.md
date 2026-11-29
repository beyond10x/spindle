---
format: aep.planning-md/3
id: review-result:wave40-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: approve

Both round 2 findings are fixed, and no round 2 edit brought in a new blocker.

- `each_question_inside_the_feed_wait_takes_a_turn_of_its_own` (feed-turn-wait story :47-56) no longer checks which read returns first; it checks that the second reader's questions appear in the stub's `asked` record before the 500 ms release, between two of the first read's questions. Deterministic: the loop in `published` (`sqlite.rs:1306-1368`) has the first read ask again at about 155, 255, 355 and 455 ms, and the second reader asks at once when it starts at 100 ms, margins of tens to hundreds of milliseconds. A change that holds the turn across the wait leaves the second reader in `Turns::take` until after the release (`sqlite.rs:1615-1651`). Buildable with `Withholding`: the test can build `SharedReading` from `LogStore<Withholding>` through the D2 test constructor; `asked` (`sqlite.rs:3718`) records only `held_back` today and must also record the `answers` questions, the asking reader and the count of turns in use, as the story says. With one turn and every question taking it, only one thread runs a database call at a time, which settles the single-thread runtime question for these tests.
- `too_few_commands_fail_naming_the_counts` (small-view story :50-53) uses 3 idle and 7 reading times and an 8 s deadline and requires "3 idle", "7 reading", the value of `MIN_COMMANDS` and "8s" (`Duration::from_secs(8)` prints "8s").
- Round 2 changed only the scope of request-histogram-operation-labels (both new paths exist). The vm-guest, qemu-tcp and kernel-single-backend stories did not change between 9047a7138 and 8313cb717. Every stated test duration is under 60 s; the PostgreSQL lane test is under 15 s.

Not established: how the stub sees the number of turns in use while `Turns` is held by value inside `SharedReading` (a design question); whether a loaded runner stalls a thread for more than about 300 ms.
