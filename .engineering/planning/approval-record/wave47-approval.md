---
format: aep.planning-md/3
id: approval-record:wave47-approval
kind: approval-record
status: accepted
title: Wave 47 bounds the macOS lanes and the docs page check and declares the key figures
relations:
- decides: story:macos-lanes-within-budget
- decides: story:docs-page-check-cached
- decides: story:kpi-catalogue-specified
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T18:23:05Z", actor: "human:operator", revision: 2}
---
Wave 47 takes `story:macos-lanes-within-budget` (U1), `story:docs-page-check-cached` (U2) and `story:kpi-catalogue-specified` (U3), the first three stories of `epic:kpi-ratchet`, planned by the coordinator on 2026-11-29 on the owner's order to declare key figures on the specification and never let one get worse.

U1 and U2 fix the two budget defects the epic's measurement found: the macOS lanes get the 60 s per-test kill and a step bound, failing on a test set that differs from the `cargo test` lines they replace, and the generated-page check restores a Rust cache, its bound set from its cold time. U3 declares all 35 figures in the specification: the shared types of `spindle.kpi`, one enum per lane, and one catalogue per lane under `ess/kpi/`, with no baseline yet.

Plan critics on the epic's ten stories: round 1 asked for revisions in all four lanes (blockers: the figures were not declared in the specification, no single writer of measurements, a docs check step that would fail on another job's figure, a release build added to the Gate without a bound, wall-clock baselines that waited for later runs, two stories in the same lines of one script). Round 2 approved parallel safety and left one warning each in acceptance, design and scope, all on the release-artefact story; they were fixed without a third round. The wave forks from `wave/46` after its close and release 0.41.0 follows it.
