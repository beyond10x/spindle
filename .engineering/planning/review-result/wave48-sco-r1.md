---
format: aep.planning-md/3
id: review-result:wave48-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 48
relations:
- reviews: story:run-component-answers-external-causes
- reviews: story:deploy-launches-any-model
- reviews: story:kpi-ratchet-check
revision: 1
---
needs-revision (scope critic, round 1, wave 48)

1. blocker, story:run-component-answers-external-causes: D5 A adds a refusal (timeout_ms over 5000) the parent did not ask for and the Outcome omits; it narrows "any specification" while the served run accepts 1-30000. Fix: D5 B as default (help sentence only, no refusal, no SETTLE_WITHIN export, no case), or a separate story. Cite story :115-120 against epic/split-run.md:12-13.
2. warning, same story: Why does not cite the epic outcome "runs one component of any specification in its own process" (epic/split-run.md:12). The epic's story table (epic/split-run.md:62-73) lists neither this story nor deploy's relation to it. Fix: cite it; add a row or say the table is not updated.
3. warning, story:deploy-launches-any-model: Outcome hides that a deployed rally no longer opens or plays a match (D2, rally_still_deploys; D4 rewrites docs/design/observe.md:384). Fix: state it in the Outcome as a consequence and record the decision.
4. warning, same story: "any specification" but D1 keeps refusing [seed] and [decisions] (deploy.rs:43-44). Fix: one Outcome sentence naming what deploy still refuses.
5. warning, story:kpi-ratchet-check: Why quotes "One check, task check:kpi ..." which is not in the epic; real lines epic/kpi-ratchet.md:29 and :36. Fix: quote the real sentences with path:line. Cite story :83.

Out of lane: kpi-ratchet-check D3 (compares sampled figures only on GITHUB_ACTIONS=true) is a drafter choice; "Lines read at fca2e6444" stamp is older than a6657c3fa; "four rules plus two" against six bullets.
