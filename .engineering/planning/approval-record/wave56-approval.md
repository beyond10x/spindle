---
format: aep.planning-md/3
id: approval-record:wave56-approval
kind: approval-record
status: accepted
title: 'Wave 56: a view that needs another process''s store is refused by name'
relations:
- decides: story:cross-component-view-refused
- decides: story:postgres-lane-lease-case-headroom
revision: 3
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T12:42:10Z", actor: "human:operator", revision: 2}
---
Wave 56 takes `story:cross-component-view-refused` (U1), the last open story of `epic:split-run`, and `story:postgres-lane-lease-case-headroom` (U2), a lane defect of `epic:kpi-ratchet`. The coordinator approved U1 on 2026-12-01 under the owner's standing order that spindle keeps moving with its planned features. U2 joined on 2026-12-01 on the operator's decision (its D5 B), after the PostgreSQL lane failed its 15 s per-test bound on CI run 46648713164 with the paused-leader case at 18.0 s (10.7 to 13.0 s on the 13 runs before).

Plan review of U1: the body was refreshed against 8054cd589 (wave 55 integrated) and judged by four critics. Round 1: design and parallel safety approved; acceptance asked for a fixture whose view really reads another component and a command that writes such rows on a split host, and for guards to be named; scope asked that a component's start lines not widen beyond the refused views. Round 2: acceptance and scope approved.

Plan review of U2: the body was drafted against 13b6ea739 and judged by four critics. Round 1: acceptance approved; scope and parallel safety asked for the test count in `kpi/baseline/test.json`, which U1 also moves; design asked to establish which timer ends the foreign-table-lock case, to have the type that owns the bound refuse an out-of-range value, to name the consumers of the setting, to add `decomposes epic:kpi-ratchet`, and to state the pause search's share. Round 2: design, scope and parallel safety approved.

Decisions taken with the plan: U1's host refuses such a view before it reads a row, in `row_of`, `list_of` and `Reader::list_of`, through `reads_reaching` beside `reads` (D1 A); the front's surface names the view in its start lines and `/api/served` and relays the component's `501` (D2 A); a component prints only its refused-view lines at start (D3 B); its cases run on a new `split-view` fixture (D4 A). U2's store transaction bound becomes a field of `Database` read from the setting `database_transaction_timeout`, whole seconds 1 to 10 as a test knob, default 10 s, refused out of range by `PostgresStore::open` (D1 A, D2 A); the paused-leader case runs it at 3 s (D3 A); the foreign-table-lock case and the pause search stay as they are (D4, D6). Each unit takes its own test count; the coordinator takes the count once on the integration commit after both units merge.
