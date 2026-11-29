---
format: aep.planning-md/3
id: review-result:wave48-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 48
relations:
- reviews: story:run-component-answers-external-causes
- reviews: story:deploy-launches-any-model
- reviews: story:kpi-ratchet-check
revision: 1
---
needs-revision (design critic, round 1, wave 48)

1. warning, story:run-component-answers-external-causes (:42-43 against :115-119): Outcome says causes answered "as a served run answers them", but D5 A adds a refusal (timeout_ms over 5000) and a public SETTLE_WITHIN the Outcome omits. Fix: state it or take B.
2. warning, story:deploy-launches-any-model (:81-84): "any specification", but Deploy has only --environment, --placement, --port (cli.rs:847-858) and deploy.rs:43-44 refuses [decisions]; a deployed instance answers only causes bound to an [http.<name>] call; operator-prompt or decisions-file causes still exit 1 "this host answers no external cause". Fix: say so in D3 or the Outcome and in the Deploy help (cli.rs:844-846), or narrow the claim.

Sound: no cycle; only edge deploy informed_by external causes; kpi-ratchet-check depends on wave 47 stories merged (1db2e78c8, 6fc7661f7); cli.rs hunks separate; D1-D5 citations match a6657c3fa.
