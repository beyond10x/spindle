---
format: aep.planning-md/3
id: story:runaway-delivered-count
kind: story
status: draft
title: A runaway request counts as delivered only the envelopes whose command ran
relations:
- serves: vision:spindle
- informed_by: story:request-span-tree
revision: 1
---
## Outcome

At the delivery limit of a request (the runaway path), `spindle_bindings_total{carried="delivered"}` counts only the envelopes whose bound command ran: the envelope received when the limit is reached is counted as dropped, not delivered.

Found by the adversary of wave 60 (`story:request-span-tree`), 2026-12-02: `receive` counts the envelope as delivered before the limit check (`crates/spindle-host/src/host.rs:3285` with `crates/spindle-telemetry/src/endpoint.rs:551`); that envelope is then neither run nor counted as dropped. Measured on a runaway request: the delivered count rose by 10,001 while 10,000 bound commands ran. The code is the same before wave 60 (29a5d843).

## Acceptance

- A request that reaches the delivery limit raises the delivered count by exactly the number of bound commands it ran, and the dropped count by the envelopes it did not run; red before on the off-by-one, green after.
- The binding spans of a traced runaway request equal the delivered count it raised.

## Scope

- `crates/spindle-host/src/host.rs`: the runaway path of `settle_here` and `discard`.
- `crates/spindle-telemetry/src/endpoint.rs`: where `receive` counts a delivery.
