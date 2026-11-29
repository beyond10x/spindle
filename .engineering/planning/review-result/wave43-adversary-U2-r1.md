---
format: aep.planning-md/3
id: review-result:wave43-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Adversary, wave 43 U2 (story:qemu-pair-reply-acknowledged), round 1, on a32c17370; cases at dd147ff9d (adv/w43-u2).

Verdict: CONFIRMED. Cases executed 35 -> 39, red 0.

1. Warning (introduced). crates/spindle-qemu/tests/spindle-qemu/probe.rs:251: the unit's loopback cases pass for a call without the write-side shutdown and for one without (or with a zero) acknowledgement wait, because over loopback the send queue is empty after the read and the kernel acknowledges a FIN at once. adversary_w43_u2 now catches all three mutants (a one-page stdout pipe that blocks the probe with the socket open; a small window holding the probe's 6000-byte line unread).
2. Note (introduced, infeasible). crates/spindle-qemu/src/bin/probe.rs:192: end_exchange checks its EXCHANGE deadline only after a read returns data, so a trickling server holds call for up to about 2x EXCHANGE; serve never trickles.
3. Note (introduced, infeasible). crates/spindle-qemu/tests/spindle-qemu/microvm.rs:310: if west's FIN never reaches east, east reads 30 s past the reply; a late reply would turn a west failure into a PAIR-deadline failure. The case is red either way.

Attacked, not broken: a reset after the reply, a reply with no newline, more data after the reply; SIOCOUTQ counts the FIN; a server that never sends end of stream ends call after 30 s; no product crate changed.
