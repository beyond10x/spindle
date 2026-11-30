---
format: aep.planning-md/3
id: story:value-source-through-a-stored-reference
kind: story
status: draft
title: A value source reads through a reference stored on the subject row
relations:
- serves: vision:spindle
revision: 1
---
# A value source reads through a reference stored on the subject row

## Outcome

A value `{related: …}` in `sets:` or an event payload that reads a field of the row a reference
field of the subject row names (`Campaign.caller_id` of the row `subject.campaign_id` names) is
served by `b10x-spindle run`, one hop, from the store as it was before the outcome. Today it is
refused as unsupported ("the value source … of the row subject.campaign_id names", seen on 0.25.0);
the status page lists "A chain that starts at a field of the subject stays refused"
(`crates/spindle-docs/src/status.rs:278`). An absent `Optional` reference leaves the value absent,
as the chain through the input does.

The first step reads what ESS's interpreter answers for this source at the pinned ESS version, and
checks the current release.

## Why

Requested by a model author whose dial item takes the caller id of its campaign.
