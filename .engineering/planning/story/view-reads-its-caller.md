---
format: aep.planning-md/3
id: story:view-reads-its-caller
kind: story
status: draft
title: A view selects rows by an attribute of its proven caller
relations:
- serves: vision:spindle
- informed_by: story:view-filter-on-optional-field
revision: 1
---
# A view selects rows by an attribute of its proven caller

## Outcome

A served view reads an attribute of the caller the request proves (a proxy's caller header, a verified token or a fixed caller) where ESS's language lets a view read it, so a view can answer only the rows of the caller's organization and a caller cannot ask for another organization's rows by changing a parameter.

Today a view reads only its path and query parameters (`crates/spindle-ingress/src/answer.rs`), and a view no actor's `may:` names is open, as in ESS. ESS's language has views read no caller (`ess/docs/design/language-grids.md:53`): `caller.<attr>` in a view filter is refused (`ESS-VIEW-003`), and ESS's story `story:a-view-selects-rows-by-a-caller-attribute` (draft) waits on an owner decision of ESS. Spindle answers what ESS's interpreter answers, so this story starts only once ESS ships its form, and follows it.

Requested by a consumer that serves a developer-tools application on spindle and needs per-organization rows.

## Acceptance

- With ESS's form of a caller-bound view selection, a served view answers the rows ESS's interpreter answers for the same caller, through each caller source (proxy header, token, fixed caller).
- A request whose caller proves no such attribute is refused as ESS's interpreter refuses it.
- A parameter a caller sends cannot widen the rows beyond those of its attribute.
