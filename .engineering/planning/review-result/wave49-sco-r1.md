---
format: aep.planning-md/3
id: review-result:wave49-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision, warnings only (scope critic, round 1, wave 49)

1. warning, story:spec-inputs-through-symlinks (:37): Outcome says outside links 'stay refused', but D3 (:82-84) and D5 (:89-95) add refusals (an outside manifest link is read today, lib.rs:263-265; a walked symlinked .yaml is skipped). Fix: state it, mark CHANGELOG breaking, mark D3/D5 for operator confirmation or take D5 B/C. (Story leaves wave 49: waits for ESS.)
2. warning, story:command-input-decimal-text (:56-59, D4 :124-126, D6 :136-142): the console event list, instance history and the egress webhook fields change too; the webhook is an outbound contract; no narrower option; D6 audits only in-repo consumers. Fix: a decision with options for console and egress; D6 names external webhook receivers as the breaking audience.

Coverage: six requests each claimed by one story. Out of lane: the guard text {all: [defined(f), <whole filter>]} is wrong for a compound filter (design).
