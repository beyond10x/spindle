---
format: aep.planning-md/3
id: review-result:wave45-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 45
relations:
- reviews: story:queue-families
- reviews: story:run-one-component
revision: 1
---
Verdict: needs-revision (6 warnings).

1. queue-families the_oldest_envelope_ages_on_the_clock names no state where an envelope stays staged while the scrape reads (host flushes right after staging, host.rs:2745-2746; rally bindings on_failure: drop).
2. a_peer_that_does_not_acknowledge_is_seen_by_the_scrape uses adversary_links.rs, whose hosts load rally (all at_most_once); no at_least_once specification over TCP is named (fixtures/adversary/notice has one).
3. the_outbox_depth_is_what_waits and a_pending_tick_is_shown describe gauges but D8 reaches the states at the source, where no gauge is written; where the gauge is read is not said.
4. The families line holds three outcomes.
5. run-one-component a_second_specification_runs_split: where shelf's count is read is not said (shelf in_process, no view).
6. 'play --component keeps its behaviour ...; cli.md regenerated and docs-check passes' holds two outcomes.
