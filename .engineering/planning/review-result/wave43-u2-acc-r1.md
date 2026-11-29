---
format: aep.planning-md/3
id: review-result:wave43-u2-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: needs-revision (2 blockers, 1 warning).

1. Blocker. Acceptance 1 ("a caller that reads the reply and closes makes `serve` end OK", red on
   the base) does not hold: on loopback a caller that reads and closes ACKs at once, so the case is
   green on the base, and a `serve` that skips the end-of-stream read also ends OK. The case that
   turns red is acceptance 2 (a caller that never reads: its kernel still ACKs the 21 bytes, so
   the base `serve` ends OK). Acceptance 1 should check that `serve` has not ended while the caller
   holds the connection open after reading.
2. Blocker. D2's quarantine has no observable and contradicts the acceptance: a quarantined case
   cannot pass 20 of 20 runs, and its nextest filter would go in `Taskfile.yml:262` or
   `.config/nextest.toml`, which acceptance 4's allowed paths exclude.
3. Warning. Acceptance 3 has no before-state (the case already passes on this host) and joins two
   outcomes; one green CI job is a single sample.

Notes passed on: waiting for the caller's FIN brings back the risk the comment at probe.rs:112-115
names (the calling guest powers off after it closes); `adversary_w40_u3::a_serving_probe_runs_until_its_reply_is_acknowledged`
(adversary_w40_u3.rs:168-201) expects `serve` to exit OK within 5 s while the caller holds the
connection open, and goes red under D1.
