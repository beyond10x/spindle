---
format: aep.planning-md/3
id: approval-record:wave57-approval
kind: approval-record
status: accepted
title: 'Wave 57: every component process of a split run answers the reserved routes'
relations:
- decides: story:component-process-observe
- decides: story:ci-downloads-retry-every-error
revision: 3
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T14:54:51Z", actor: "human:operator", revision: 2}
---
Wave 57 takes `story:component-process-observe` (U1), order 9 of `epic:runtime-observability-depth`, whose dependencies are implemented: `story:metric-families-route`, `story:run-one-component` and `story:live-topology`, and since wave 56 `epic:split-run` with `story:front-ingress` and `story:cross-component-view-refused`. The coordinator approved it on 2026-12-01 under the owner's standing order that spindle keeps moving with its planned features.

Plan review: the body was refreshed against 6d220ff56 (wave 56 integrated) and judged by four critics. Round 1: all four asked for changes: acceptance for cases that prove the observe listener is guarded, that the observe flags take effect on a component and that a trusting component needs the proxy secret for a scrape; design for one surface and one recorder shared by the decider and the listener; parallel safety for a held port for every listener a child binds and a scope that matches the body; scope for all four routes on the split rally processes and admission timing on a component host. Round 2: design and scope approved; acceptance asked that the no-operation case probe the derived command routes, parallel safety that the external-answer case hand its ingress over. Round 3: acceptance and parallel safety approved.

Decisions taken with the plan, each the plan's default: a component reached over the network answers the routes on its ingress behind its guard (D1 A); a component reached in process only answers them on a new loopback `--observe-listen` address, required there and refused beside an ingress (D2 A), guarded by `ingress_token` (D3 A); a component's topology holds only its own component (D4 A); `deploy` passes no new flag (D5 A); `admit` builds the one surface the process observes on and the decider shares its recorder (D6 A); the summed-counts check is a new four-process case (D7 A); a component host times its own admission (D8 A). `story:trace-crosses-processes` now depends on this story.

U2, `story:ci-downloads-retry-every-error`, a defect of `epic:kpi-ratchet`, joined on 2026-12-01 on the coordinator's decision under the same order: two CI runs that day (release.yml run 46655737344, the zig download; ci.yml run 46672816339, the Firecracker VM job's fetch) failed on an external download answering HTTP 618, which `curl --retry 3` does not retry, and went green only on a rerun of the failed job. Plan review of U2: the body was drafted against 5e8eac381 and judged by four critics. Round 1: design and parallel safety approved; scope asked to drop a header edit the guard forbade, acceptance that the guard read `curl` after shell words such as `if !`. Round 2: scope approved; acceptance asked for one fault per refusal case. Round 3: acceptance approved.

Decisions taken with U2's plan, each its default: every pinned download takes `--retry 5 --retry-all-errors --retry-max-time 120` (D1 A); a new guard `scripts/check-downloads.sh` with a self-test, run by `task check` (D2 A); one real-curl case in `scripts/firecracker-fetch.test.sh` on a `file://` source missing at the first attempt (D3 A); no new row in the path classification or the gate-scripts adversary (D4 A); the story decomposes `epic:kpi-ratchet` (D5 A).
