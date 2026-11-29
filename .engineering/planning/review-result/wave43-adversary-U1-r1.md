---
format: aep.planning-md/3
id: review-result:wave43-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 43 U1
relations:
- reviews: story:control-process-metrics
revision: 1
---
Adversary, round 1, on wave 43 U1 (story:control-process-metrics), unit 7f783a927.
Cases committed at 5a7e805ab on adv/w43-u1 (crates/spindle-control/tests/spindle-control/adversary_w43_u1.rs): 3 cases, 3 red on the unit.
Suite: spindle-control and spindle-ingress, 335 run, 332 passed, 3 failed.

Verdict: NEEDS-CHANGE.

1. crates/spindle-control/src/hub.rs:140, introduced, blocker. `Hub::frame` kept whichever frame
   arrived last without comparing `sequence`. A sender that reconnects after a write timeout can
   leave older frames on its old connection's reader (collect.rs:18-21), so an older frame read
   later lowered a served counter 5 -> 2, against D5. Case
   `an_older_frame_read_later_does_not_lower_a_count`.
2. crates/spindle-ingress/src/observe/metrics.rs:871, introduced, note. `framed` paired frame values
   with catalogue entries by position, so one value the catalogue lacks dropped every later value.
   Reached only by a control process and an instance on different specifications. Case
   `a_frame_with_a_counter_the_catalogue_lacks_still_writes_those_it_names`.
3. crates/spindle-ingress/src/observe/metrics.rs:625, introduced, note. A frame histogram with more
   counts than bounds wrote several `le="+Inf"` buckets of one series. Reached only by a malformed
   frame. Case `a_histogram_of_a_frame_writes_one_inf_bucket_per_series`.
4. metrics.rs:353, introduced, warning. The label name `instance` is the one Prometheus sets on
   every scraped series; with the default `honor_labels: false` the placement id arrives as
   `exported_instance`.
5. ess/domains/observe.yaml:603, introduced, note. D1 asks that the label join the list of labels
   holding values Spindle defines; the list still ended at `timed`.
6. crates/spindle-control/src/control.rs:158, pre-existing, warning, not verified. `free_address`
   releases the port before the instance binds it; a port taken in between makes the fixture
   panic before pad-0's seed. Suspected cause of the 1-in-24 failure of
   `the_control_process_has_a_series_per_instance`.

Attacked without a break: escaping of label values; two components writing one family; the
families answer against the exposition; the served run's exposition byte for byte; the token and
`Host` guards; an exited instance keeps its series (D5); an instance with no frame has no series
(D11).
