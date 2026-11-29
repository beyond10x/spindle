---
format: aep.planning-md/3
id: story:feed-turn-wait-under-long-hold
kind: story
status: draft
title: A feed read waiting for its turn outlasts a read held back up to the ceiling
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

A PostgreSQL feed read that waits behind another read's turn does not fail at the 30 s wait per
turn (`TURN_WAIT`, `crates/spindle-kernel/src/sqlite.rs`) while the read ahead of it may hold
its turn up to the 120 s ceiling that wave 39 gave a read held back by an older write
transaction.

## Why

Found by wave 39's U3 implementor and adversary: U3 let a read wait up to 120 s while an older
write transaction holds the feed back, but `TURN_WAIT` still ends every other waiting read at
30 s, so a second reader can fail where the first one is allowed to wait.

## Acceptance

- Two feed reads on one store, the first held back by an older write transaction for longer than
  30 s and less than the ceiling: both return the event, each test under 60 s.
- A read whose turn never comes still fails within the ceiling and names the wait.
