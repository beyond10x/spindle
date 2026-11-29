---
format: aep.planning-md/3
id: review-result:wave44-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (4 warnings, no blocker). Read at 77d4de07a.

story:binding-external-timer-durations
1. D3 and two acceptance lines rely on `FRAMED_FAMILIES`, `framed` and the control tests that
   `story:control-process-metrics` creates; no `depends_on` edge runs to it.
2. D2 takes the sending instant from the host's `Clock`, but `Sender::flush` stamps it with
   `Instant::now()` and `spindle-channel` does not depend on `spindle-timer`; the body must choose
   between `flush` taking a wall instant from the host and `Sender` holding a clock.

story:control-instance-port-bound-by-the-instance
3. The held listeners are covered only for a launched instance; when placement refuses it, its
   target is not `process`, or its launch fails, peers would connect into a queue nobody accepts
   where today they are refused. The listeners must close in those cases.
4. D2 puts the two sockets on descriptors 3 and 4 with no rule for a socket already on 3 or 4;
   the ingress is bound before the link listener, so the first instance's sockets can land on 3
   and 4 and the copy leaves the link listener on both. Move each socket to 5 or higher first.

The `Envelope` field holds: frames are JSON, unknown fields are accepted, frames without the field
still parse. Note passed on: `sent_at_us` comes from the peer; a very old value writes an
arbitrarily long duration.
