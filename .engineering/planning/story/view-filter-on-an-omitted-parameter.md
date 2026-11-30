---
format: aep.planning-md/3
id: story:view-filter-on-an-omitted-parameter
kind: story
status: draft
title: A view filter on an omitted optional parameter answers or names its reason
relations:
- serves: vision:spindle
- informed_by: story:view-filter-on-optional-field
revision: 1
---
# A view filter on an omitted optional parameter answers or names its reason

## Outcome

A view whose filter compares a field with an optional parameter the read leaves out (`session_id == param.session_id`, the read sending no `session_id`) answers as ESS's interpreter answers it, or is refused with an error that names the parameter and the reason; it is never answered `501`. Today 0.43.0 answers `501` for a bare filter of that form, and the consumer keeps a `defined(session_id)` guard as a workaround. `story:view-filter-on-optional-field` named the guard for a row that holds no value; it left "a parameter left out" unchanged, which this story closes.

## Why

Reported by a consumer on 0.43.0. A `501` reads as "spindle does not support this", which is wrong for a filter ESS's validator accepts.

## Acceptance

- What ESS's interpreter answers for the read without the parameter is recorded first (a row list, an empty list, or a named refusal), with the ESS version.
- spindle answers the same on memory, SQLite and PostgreSQL; a case for each fails before the change.
- No path of a view read with an omitted optional parameter answers `501`.
