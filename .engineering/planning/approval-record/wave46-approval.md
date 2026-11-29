---
format: aep.planning-md/3
id: approval-record:wave46-approval
kind: approval-record
status: accepted
title: Wave 46 fires periodic bindings in run and specifies the console pages
relations:
- decides: story:periodic-bindings-in-run
- decides: story:console-pages-specified
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T15:49:25Z", actor: "human:operator", revision: 2}
---
Wave 46 takes `story:periodic-bindings-in-run` (U1, `epic:split-run`) and `story:console-pages-specified` (U2, `epic:observability-console`), planned by the coordinator on 2026-11-29 under the host operator's standing rule and the operator's order that spindle keeps being developed.

U1 starts the periodic bindings a served `run` and `run --component` host, with host context fields from the setting `host_context_<field>`, through one tick driver the three wall-clock loops share; it is the first gap of `story:deploy-launches-any-model`. U2 declares the observability console's sources and pages in `spindle.observe`, with latency and error rules that choose families by level, kind, unit, labels and label values, and two fixtures derived from the IR.

Plan critics: round 1 asked for revisions in acceptance, design and scope (blockers: the measure rules did not pick one family, the system pages had no level, a dotted setting name would load as a nested table) and approved parallel safety; round 2 left one blocker each in acceptance and design (error values without a source, an event page with no family) and two scope warnings, fixed without another round of scope; round 3 left one blocker that acceptance and design both named with the same fix (rally's `MatchId` is a newtype of `String`) and nine warnings. All were fixed after round 3 as the critics proposed, without a fourth round. The wave forks from `wave/45` after its close, and release 0.40.0 follows it.
