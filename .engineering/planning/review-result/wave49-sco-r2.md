---
format: aep.planning-md/3
id: review-result:wave49-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision, warnings only (scope critic, round 2, wave 49)
Round-1 resolved.
1. warning, probes (:98-102, :229): D3 refuses a binding route at /livez or /readyz and stops GET /{id} reaching livez; CHANGELOG not marked breaking. Fix: mark breaking, name the affected model.
2. warning, cloudspec (:154-158, :55-61): D5 adds exit-1 refusals for CLOUDSPEC_ESS_SYSTEM and CLOUDSPEC_ESS_DOMAIN (map to no flag), no decider named. Fix: name the decider or take C (name them in the D6 stderr line, no refusal).
3. warning, value-source (:84-85, :36-38): D2 admits via as the subject's identity field and D1 extends to an error's fields; neither in the Outcome nor tested. Fix: drop, or decision plus case each.
Out of lane: decimal D4 writes an aggregate binary64 as exact digits (long expansions?).
