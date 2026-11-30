---
format: aep.planning-md/3
id: story:view-filter-on-optional-field
kind: story
status: draft
title: A view filter on an Optional field answers its rows
relations:
- serves: vision:spindle
revision: 1
---
# A view filter on an Optional field answers its rows

## Outcome

A view whose filter compares an `Optional` field of the row with a parameter
(`session_id == param.session_id`) answers its rows on `b10x-spindle run`, where today the read is
refused `501`: "the filter `session_id == param.session_id` is unknown for a row, so the model does
not determine the rows it holds" (`crates/spindle-host/src/view.rs:976`, seen on 0.25.0). Asked: a
row whose field is absent is not held.

The first step reads what ESS's interpreter answers for this filter at the pinned ESS version
(`ess-conformance` `src/interpret/views.rs`), since spindle answers what the interpreter answers
(`crates/spindle-host/src/host.rs:2592-2595`). Where the interpreter holds the row out, spindle
does the same. Where it refuses, the story records the specification form that answers the rows
(a guard on the field's presence) and the refusal text points at it.

## Why

Requested by a model author whose view lists the items of one session, where a row's session is
set only once the item is dialled.
