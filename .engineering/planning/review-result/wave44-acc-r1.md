---
format: aep.planning-md/3
id: review-result:wave44-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (2 blockers, 3 warnings). Read at 77d4de07a.

story:control-instance-port-bound-by-the-instance
1. Blocker. The Outcome holds both ports, the link address and the ingress, but every acceptance
   line checks only the link socket (`listen`, `SPINDLE_LISTEN_FD=3`). Nothing shows the planned
   ingress address stays bound, that the child gets `SPINDLE_INGRESS_FD=4`, or that
   `play --component` serves its ingress on descriptor 4.
2. Warning. "50 of 50 runs of the whole spindle-control test binary" makes closing depend on the
   cause of the 1-in-24 failure, which the body calls suspected; the old code passes it about 12 %
   of the time ((23/24)^50), so the line separates neither done from not done.

story:binding-external-timer-durations
3. Blocker. `an_envelope_without_a_sending_instant_is_delivered_untimed` was placed in
   `crates/spindle-channel/tests/`, which has no `spindle-host` dependency; the delivery sample is
   written by the host's `deliver`, so the case holds before and after the work.
4. Warning. No acceptance shows an envelope carrying `sent_at_us` over `tcp` being timed: the
   rally case runs in one in-process `Host`, and the control tests compare family names only.
5. Warning. No acceptance line checks that `Record::Delivered` or `Record::TickLag` is emitted.
