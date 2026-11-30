---
format: aep.planning-md/3
id: approval-record:wave51-approval
kind: approval-record
status: accepted
title: Wave 51 answers a filter on an omitted optional parameter and holds the test figures
relations:
- decides: story:view-filter-on-an-omitted-parameter
- decides: story:kpi-test-figures
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-30T06:24:09Z", actor: "human:operator", revision: 2}
---
Wave 51 takes `story:view-filter-on-an-omitted-parameter` (U1) and `story:kpi-test-figures` (U2). The coordinator approved them on 2026-11-30 under the owner's standing order that spindle keeps moving and the owner's order that spindle holds key figures it never goes below (`epic:kpi-ratchet`).

U1 answers a view read that leaves out an `Optional` parameter its filter compares with: where a row's value is unknown only because of that parameter, the read is refused `400` as a refusal of its parameters, naming the parameter and the two guarded forms of the filter, on memory, SQLite and PostgreSQL. A filter unknown for any other reason keeps its `501`. U2 holds the workspace test count, the skipped count and the test steps' times against `kpi/baseline/test.json`.

Plan review of U1: three rounds by four critic agents. Round 1 asked for revisions in all four lenses: the detail's quoted forms now match what the flow writer prints, the fixture is named, the last acceptance bullet is narrowed to filters naming the omitted parameter, D5's second case has its own bullet, the PostgreSQL cases name `task check:postgres` and must be seen running, and the order against `story:kpi-test-figures` on `kpi/baseline/test.json` is stated. Round 2 found the conformance task misnamed (now `task check:conformance`), and a `task check:kpi` bullet was added for the runtime figures. All four approved in round 3.

Plan review of U2: approved in rounds 3 to 5 with the other KPI lane stories (recorded at wave 50). In this wave's rounds 2 and 3 its line references to `scripts/kpi-catalogue.adversary-test.sh` were moved to the 37-row table that wave 50 left, together with those of `story:kpi-build-figures`, `story:kpi-docs-figures` and `story:kpi-ci-job-figures`; all four critics approved in round 3.

`story:kpi-build-figures` and `story:kpi-docs-figures` depend on U2, and `story:kpi-ci-job-figures` on both, so they wait for waves 52 and 53. `story:commands-as-fast-as-0-25`, planned beside U1 in round 1, is withdrawn at the close of wave 50 because its reporter withdrew the figure. Merge order U1, U2.
