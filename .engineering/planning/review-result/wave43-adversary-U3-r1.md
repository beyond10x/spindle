---
format: aep.planning-md/3
id: review-result:wave43-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 43 U3
relations:
- reviews: story:concurrent-reads-deadline-case-steady
revision: 1
---
Adversary, wave 43 U3 (story:concurrent-reads-deadline-case-steady), round 1, on 38ede6518; case at d9cf2bf9f (adv/w43-u3).

Verdict: CONFIRMED. Cases executed 301 -> 302, red 0. joins was not broken: no late block in 20 forced runs nor in 2,528 copies under load.

1. Warning (introduced). adversary_concurrent_reads.rs:443-460: the_blocks_stop_at_their_deadline asserts only on the starts joins itself recorded and compared with the same deadline, and counts blocks by those starts, so mutants m1-m4 of joins stayed green (late block after the switch wait, reading taken before the wait, start recorded after the first command, unrecorded blocks run past the deadline). The adversary's case adversary_w43_u3_no_block_begins_after_a_switch_taken_past_the_deadline observes the commands through the Submit function and fails all six mutants, 20 of 20 each.
2. Warning (introduced). adversary_concurrent_reads.rs:322: dropping D1's '|| begun >= deadline' left every test of the unit green; the added case forces the switch past the deadline and fails it.

Load: the added case 0 of 640 copies at 128 at a time, 3 of 768 at 256 (its own 'observed nothing' check); the unit's case 0 of 768 at 256.
