---
format: aep.planning-md/3
id: approval-record:wave56-approval
kind: approval-record
status: accepted
title: 'Wave 56: a view that needs another process''s store is refused by name'
relations:
- decides: story:cross-component-view-refused
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T12:42:10Z", actor: "human:operator", revision: 2}
---
Wave 56 takes `story:cross-component-view-refused` (U1), the last open story of `epic:split-run`. The coordinator approved it on 2026-12-01 under the owner's standing order that spindle keeps moving with its planned features.

Plan review: the body was refreshed against 8054cd589 (wave 55 integrated) and judged by four critics. Round 1: design and parallel safety approved; acceptance asked for a fixture whose view really reads another component and a command that writes such rows on a split host, and for guards to be named; scope asked that a component's start lines not widen beyond the refused views. Round 2: acceptance and scope approved.

Decisions taken with the plan: the host refuses such a view before it reads a row, in `row_of`, `list_of` and `Reader::list_of`, through `reads_reaching` beside `reads` (D1 A); the front's surface names the view in its start lines and `/api/served` and relays the component's `501` (D2 A); a component prints only its refused-view lines at start (D3 B); the cases run on a new `split-view` fixture and no existing fixture changes (D4 A).
