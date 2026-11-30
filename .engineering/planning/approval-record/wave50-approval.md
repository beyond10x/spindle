---
format: aep.planning-md/3
id: approval-record:wave50-approval
kind: approval-record
status: accepted
title: Wave 50 delivers the deployment generator's event delivery, an identity re-key and the first two key-figure lanes
relations:
- decides: story:run-reads-cloudspec-events-environment
- decides: story:an-update-that-writes-the-identity-moves-the-row
- decides: story:kpi-runtime-figures
- decides: story:kpi-release-artefact-figures
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-30T04:18:37Z", actor: "human:operator", revision: 2}
---
Wave 50 takes `story:run-reads-cloudspec-events-environment` (U1), `story:an-update-that-writes-the-identity-moves-the-row` (U2), `story:kpi-runtime-figures` (U3) and `story:kpi-release-artefact-figures` (U4). The coordinator approved them on 2026-11-30 under the owner's standing order that spindle keeps moving and the owner's order that spindle holds key figures it never goes below (`epic:kpi-ratchet`). U1 delivers what was promised to the deployment generator for 0.44.0.

U1 lets a served `run` post events to the consumers that `CLOUDSPEC_ESS_*` variables name. There are two forms: one consumer (`_EVENTS_URL`, `_EVENTS`, `_EVENTS_TIMEOUT_MS`), or several (`_EVENTS_CONSUMERS` with variables per consumer). Each consumer is a call with its own egress lane and cursor, and `CLOUDSPEC_ESS_STATE_DIR` is the state directory where `sqlite` is bound. U2 re-keys a row whose `updates:` writes its identity, as ESS's interpreter does (ess/23), through the write group every store already commits atomically. U3 counts the runtime cost of two fixed workloads exactly and holds it with the baseline. U4 records the published binary, image and UI bundle sizes in the release workflow and refuses to publish one that grew past its baseline.

Plan review of U1 and U2: two rounds by the planning session itself, then an independent round by four critic agents and re-checks. Design approved in round 1. Acceptance asked for revisions in rounds 1 and 2 and approved in round 3. Parallel safety asked in rounds 1 and 2 and approved in round 3. Scope asked in round 1 and approved in round 2. U1 gained refusal cases for `--scenario` and `--component`, a half-set single form, the default and set timeouts reaching the call, the 63-character name limit, a precedence pin marked as passing before, a measured-time rule in place of a summed bound, docs lines for the deployment and `[egress]` pages, and an adversary case on the Taskfile's unsets. U2 states its IndexedDB claim as resting on no store change, drops a retry the code does not have (a racing creation refuses the group and the caller sees the store error, with a kernel-level case), and runs the carried re-key case on SQLite too. Both name the generated status pages they share.

Plan review of the six KPI lane stories: rounds 3 to 5 by four critic agents on the bodies revised against the tree at 49631a56b. Scope approved in round 3. Acceptance, design and parallel safety asked for revisions in rounds 3 and 4: each lane story that seeds a band edits its own lines of the catalogue adversary table in the same change; the release story extracts the binary before it measures it, takes the sizes in on the release pull request before the tag, passes a pre-story backfill on a missing crate, records on its own first run without a baseline, and reads main's baseline only on a backfill dispatched with `baseline_from_main`. All four approved in round 5.

Merge order U1, U2, U3, U4; the coordinator regenerates the generated pages after the last merge. `story:decimal-text-in-dead-letters-and-replay` is withdrawn because its premise does not hold.
