---
format: aep.planning-md/3
id: approval-record:wave54-approval
kind: approval-record
status: accepted
title: 'Wave 54: test-step headroom, empty measurements refused, committed events survive a restart'
relations:
- decides: story:test-step-headroom
- decides: story:kpi-take-refuses-an-empty-measurement
- decides: story:committed-events-survive-restart
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-30T16:58:55Z", actor: "human:operator", revision: 2}
---
Wave 54 takes `story:test-step-headroom` (U1), `story:kpi-take-refuses-an-empty-measurement` (U2) and `story:committed-events-survive-restart` (U3). The coordinator approved them on 2026-11-30 under the owner's standing order that spindle keeps moving with its planned features, the owner's order that spindle holds key figures it never goes below (`epic:kpi-ratchet`), and the order that a Gate failing on runner spread is a defect taken before the next feature wave.

Plan review: the three bodies were refreshed against 33363af34 and judged by four critics. Round 1: acceptance, design, parallel safety and scope asked for revisions of U1 and U3 (the commit the step is measured on, a build-once mechanism under concurrent test processes, the parent sentences U1 serves, a failing case for `--state` with `--component`, and the shared surfaces of U1 and U3). U2 drew no finding. Round 2: acceptance, design and scope approved; parallel safety asked to name `Linking`, its `main.rs` literals and `run_component.rs` as shared. Round 3: parallel safety approved.

Decisions taken with the plan: U1 adds no `run` flag and moves each wait into a setting of the type that owns it; its conformance product is built once per run under `target/` behind a file lock and an atomic rename; its 20 Gate attempts and the seed of `test.workspace.step_ms` run on the wave's integration commit. U3 replays only `at_least_once` bindings, keeps one delivery cursor per component, and restarts both linked processes after a crash. Merge order U1, U2, U3.
