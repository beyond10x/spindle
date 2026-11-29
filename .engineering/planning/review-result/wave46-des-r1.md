---
format: aep.planning-md/3
id: review-result:wave46-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (3 blockers, 6 warnings).

1. Blocker. console-pages-specified D4: two store histograms (read, append duration) tie on level, kind, unit and labels; store errors has no countable counter.
2. Blocker. D3 vs D4: system, domain and component pages read every level, but each rule has one level; which family gives a component page its p95 is open.
3. Warning. Neither rule nor D3 says which label carries the page's node, nor how errors subsets by value (status_class 4xx/5xx).
4. Warning. D8 puts the derivation in a test only; D5 reads families.json unlisted; D7 ids repeat across models.
5. Blocker. periodic-bindings-in-run D1: a dotted setting host_context.<field> parses as a nested TOML table in a placement's settings (placement.rs:75); use host_context_<field>, add a placement case.
6. Warning. D3 due(host, now): Host::advance reads the host's clock; return type unstated; play passes --match-id, not start(host).
7. Warning. D7: the served loop has no print for a tick's report.
8. Warning. environment-and-admission.md:497 is about the Node export; drop it.
9. Warning. D1: JSON string for every field type is wrong for non-string fields; empty value unset or not.
