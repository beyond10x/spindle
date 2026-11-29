---
format: aep.planning-md/3
id: review-result:wave44-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (2 warnings, no blocker). All five round-1 findings are fixed.

1. story:control-binds-instance-listeners: `control::a_taken_link_address_still_links` named no
   failure on the current code and no window in which the test can take shelf-0's link address
   (the fixture binds `SPINDLE_LISTEN` at startup without delay, spindle-control-fixture.rs:74;
   `Control` has no link-address accessor, control.rs:396).
2. story:binding-external-timer-durations: `an_envelope_over_tcp_is_timed_from_its_sending_instant`
   stamps the frame at the injected `wall()` minus 40 ms without advancing the `ManualClock` past
   the host's start, so under D3 the frame is not timed.

Notes: `a_refused_instance_releases_its_addresses` also passes on the current code (a regression
guard); no acceptance line checks the `call` and `unanswered` sources of the external answer
separately.

Both fixed without a third round: the fixture's start delay covers its link bind and
`Control::link_address(instance)` gives the planned address, with the case red on the current
code; the tcp case advances the `ManualClock` by 100 ms after the host is built.
