---
format: aep.planning-md/3
id: approval-record:wave48-approval
kind: approval-record
status: accepted
title: Wave 48 runs any component under run and deploy, and adds the key-figure ratchet check
relations:
- decides: story:run-component-answers-external-causes
- decides: story:deploy-launches-any-model
- decides: story:kpi-ratchet-check
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T19:52:02Z", actor: "human:operator", revision: 2}
---
Wave 48 takes `story:run-component-answers-external-causes` (U1), `story:deploy-launches-any-model` (U2) and `story:kpi-ratchet-check` (U3), approved by the coordinator on 2026-11-29 under the owner's standing order that spindle keeps moving with its planned features.

U1 lets `run --component` answer external causes from the same sources a served `run` answers them: a call the environment binds, `--answer-default`, `--decisions` and a `[decisions]` table; the `run` help states the 10 s a peer waits and the 30 s a call may block. U2 makes `deploy` launch each instance with `run` in place of `play`, so a placement of any specification without a cause left to a file or the operator deploys; a deployed rally opens no match until one is opened at its ingress. U3 adds `spindle-kpi` with `record`, `check`, `take` and `seed`, `task check:kpi` last in `task check`, and the six rules of the epic, with no baseline yet.

Plan critics: round 1 asked for revisions in all four lanes (blockers: a timeout refusal the epic did not ask for, a test file listed as unchanged that the change breaks, telemetry samples read from an endpoint that carries none, an `AGENTS.md` paragraph with no stated place). Round 2 approved scope and parallel safety and left warnings in acceptance (five) and design (one: the deploy story depends on U1, not only informed by it); they were fixed without a third round. Release 0.41.0 merges into `wave/48` before the gate; release 0.42.0 follows the wave.
