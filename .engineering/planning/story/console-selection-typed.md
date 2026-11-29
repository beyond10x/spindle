---
format: aep.planning-md/3
id: story:console-selection-typed
kind: story
status: draft
title: A console page selects series by typed label values
relations:
- serves: vision:spindle
- decomposes: epic:observability-console
- informed_by: story:console-pages-specified
revision: 1
---
# A console page selects series by typed label values

## Outcome

`spindle.observe.ConsoleSelection` types its value by its label where `spindle.observe` enumerates
the label's values: a selection on `kind` takes a `MetricLabelKind`, so the `ConsolePages` schema
refuses `{"label": "kind", "value": "bogus"}`. Values taken from the model (`domain`, `name`,
`component`) stay strings.

## Why

Found by wave 46's round 2 on `story:console-pages-specified`: the same class as the error values
that round typed. `crates/spindle-cli/tests/spindle-cli/console_pages.rs` and
`adversary_w46_u2.rs` read `select` as label/value pairs, so the shape changes with them.
