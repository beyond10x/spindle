---
format: aep.planning-md/3
id: review-result:wave43-u2-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: needs-revision (2 blockers).

1. Blocker. D1 put back the wait for the caller's close that wave 40 removed, while the caller
   still powers off right after sending that close; a lost close fails `serve` after `LINGER` as
   the lost acknowledgement does now. The caller should keep its socket open after its close until
   that close is acknowledged (`SIOCOUTQ` reaches 0), at most `LINGER`, and end OK if the wait runs
   out.
2. Blocker. D1 breaks `probe::a_serving_probe_exits_once_its_reply_is_sent`
   (tests/spindle-qemu/probe.rs:82-107) and
   `adversary_w40_u3::a_serving_probe_runs_until_its_reply_is_acknowledged`
   (adversary_w40_u3.rs:191-203), which keep the connection open and expect `serve` to exit 0
   within 5 s.

Checked: no hang (`call` has a 30 s read limit, `serve` sends its end of stream before it waits);
no lost reply; Firecracker uses neither `serve` nor `call`; the guests that only wait for a
connection and the call to an address nothing answers are unaffected.
