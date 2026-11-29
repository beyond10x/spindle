---
format: aep.planning-md/3
id: review-result:wave44-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 44 U2
relations:
- reviews: story:binding-external-timer-durations
revision: 1
---
Adversary, wave 44 U2 (story:binding-external-timer-durations), round 1, on 9f5faec21; cases at b8c541752 (adv/w44-u2).

Verdict: NEEDS-CHANGE. Cases executed 1543 -> 1550, red 1.

1. Blocker (introduced). crates/spindle-ingress/src/observe/metrics.rs:813: spindle_external_answer_duration_seconds writes kind="external" with name holding the command; the MetricLabel vocabulary and the topology name an external cause <command>/<outcome>, and the series merged a command's causes per source. Red case observe::adversary_w44_u2_an_external_answer_series_names_an_external_cause. Fixed in round 2: keyed by cause, name <command>/<outcome>.
2. Warning (introduced). host.rs:2788, :2364: the unit's tests did not pin when a delivery or a tick lag is read (mutants M1, M2 survived, the injected clock never moved during a command); adversary_w44_u2 cases kill both.
3. Note. catalogue.rs:330: D4 named the binding's declaring domain; ESS 0.99.2 bindings have none, so the code labels the invoked command's domain. Story text updated at close.
4. Note. catalogue.rs:476: binding.<b>.tick_lag_us is the first binding.* name with Source::Timer.

Frame bound (720 histograms / 3,500 counters): breaks nothing; FRAME_LIMIT stays 1 MiB; 720 x 4,000 would need 1,086,976 bytes.
