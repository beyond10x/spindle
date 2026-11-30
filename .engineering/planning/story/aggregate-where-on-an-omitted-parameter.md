---
format: aep.planning-md/3
id: story:aggregate-where-on-an-omitted-parameter
kind: story
status: draft
title: An aggregate's where on an omitted optional parameter answers or names its reason
relations:
- serves: vision:spindle
- informed_by: story:view-filter-on-an-omitted-parameter
revision: 1
---
# An aggregate's where on an omitted optional parameter answers or names its reason

## Outcome

An aggregate view whose `where:` compares a field with an `Optional` parameter the read leaves out answers as ESS's interpreter answers it, or is refused as a refusal of the read's parameters naming the parameter and the guarded forms, as a view filter is since `story:view-filter-on-an-omitted-parameter`; it is not answered `501` for that reason.

## Why

`story:view-filter-on-an-omitted-parameter` covered view filters only; its implementor found that an aggregate's `where:` undecided through an omitted parameter still answers `501`.

## Acceptance

- What ESS's interpreter answers for such an aggregate read is recorded first, with its version.
- spindle answers the same on memory, SQLite and PostgreSQL, or refuses naming the parameter; a case for each fails before the change.
- An aggregate `where:` unknown for another reason keeps its `501`.
