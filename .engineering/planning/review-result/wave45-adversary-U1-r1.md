---
format: aep.planning-md/3
id: review-result:wave45-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 45 U1
relations:
- reviews: story:queue-families
revision: 1
---
Adversary, wave 45 U1 (story:queue-families), round 1, on 2e14fe9e2; cases at 8b8dafce5 (adv/w45-u1).

Verdict: INFEASIBLE (one red timing case on a built state), the rest CONFIRMED test gaps now covered. Cases executed 666 -> 675, red 1.

1. Note (introduced, judged infeasible). crates/spindle-channel/src/endpoint.rs:362: unacknowledged_by_binding scans every envelope in flight once per route; publish_queues (host.rs:1874) runs it on every publish and settle, including Host::deliver every 1 ms in run --component, which never reads the snapshot (D7). 14.6-17.8 ms per snapshot at 50 bindings and 5,000 envelopes (debug). Fixed in round 2: one pass per binding count, and no snapshot built where nothing reads it.
2. Warning (introduced). metrics.rs:1995: the unit's cases stayed green with the publish after advance, stop or in-process settle removed, the oldest instant taken as max, retry entries dropped from oldest_staged, or pending_from ignoring the pending tick; the cases in 8b8dafce5 catch each.

Attacked, not broken: publish points on error paths; no torn snapshot; a clock going backwards (age 0); D5 memory across a reset; labels in both series modes; the count 32; pending_from for open, stopping and pending; the wasm build.
