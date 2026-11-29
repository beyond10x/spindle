---
format: aep.planning-md/3
id: approval-record:wave45-approval
kind: approval-record
status: accepted
title: Wave 45 exposes what waits and runs one component of any specification
relations:
- decides: story:queue-families
- decides: story:run-one-component
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T11:56:23Z", actor: "human:operator", revision: 2}
---
Wave 45 takes `story:queue-families` (U1, step 5 of `epic:runtime-observability-depth`) and
`story:run-one-component` (U2, `epic:split-run`), planned by the coordinator on 2026-11-29 under
the host operator's standing rule and the operator's order that spindle keeps being developed.

U1 publishes an immutable queue snapshot that the scrape reads, and writes four gauges at level
`queue` in a served `run --observe`. A deployed run's gauges are `story:deployed-queue-gauges`,
filed as a draft. U2 runs one component of any specification with `run --component`, on the
launcher contract `deploy` gives `play --component`, inherited listeners included, and fires no
periodic binding. Periodic bindings in both `run` forms are `story:periodic-bindings-in-run`,
filed as a draft, which `story:deploy-launches-any-model` now depends on.

Plan critics: round 1 asked for revisions in all four lanes (a blocker in scope: the periodic
bindings `deploy` would lose; a blocker in design: two owners of the pending-tick rule); round 2
approved acceptance, design and scope; the parallel-safety warning (a missing `depends_on` on
`story:control-binds-instance-listeners`) was fixed without another round. Round 2's notes were
fixed without another round. The wave forks from `wave/44` once its two units are merged, and
release 0.39.0 follows it.
