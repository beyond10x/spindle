---
format: aep.planning-md/3
id: review-result:wave45-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 45
relations:
- reviews: story:queue-families
- reviews: story:run-one-component
revision: 1
---
Verdict: needs-revision (1 blocker, 3 warnings).

1. Blocker. queue-families D4 puts the pending rule on Timer::pending(&self, now) while D1 has the scrape compute pending on the reader's clock, and the reader holds no Timer: two owners. D4 should define what the timer puts into the snapshot per binding and the one comparison the scrape makes.
2. Warning. D1 copies emitted's shape, one Arc<Mutex> locked by the host thread (host.rs:2710) and Reader::emitted (reader.rs:186-187), contradicting 'No lock is taken on the host thread by a scrape'.
3. Warning. D1's update points omit Host::deliver -> settle_remote (host/component.rs:758-763, :846-849), where a one-component host collects acknowledgements.
4. Warning. run-one-component has no depends_on edge to story:control-binds-instance-listeners.

Sound: publish callers, pending definition, no serve.rs, no shared surface but CHANGELOG.md, no cycles.
