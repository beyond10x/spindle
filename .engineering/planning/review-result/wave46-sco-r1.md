---
format: aep.planning-md/3
id: review-result:wave46-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (5 findings).

1. console-pages-specified: no Acceptance line checks that each measure rule picks exactly one family in families.json.
2. console-pages-specified: the Scope omits served-review-pages.json; D6 should say the second fixture exists only for the external kind (not the epic's second neutral fixture, which console-model-pages claims).
3. periodic-bindings-in-run: D3 rewrites play --component's due check, which neither epic nor Outcome asks; justify as the cost of one driver or drop.
4. periodic-bindings-in-run: D4 (only the leader ticks), D5 (--stdin, --scenario, drain) have no Acceptance line; add cases or mark not tested.
5. periodic-bindings-in-run: no Decision says what changes in website/docs/examples/rally.md:125 and environment-and-admission.md:497.
