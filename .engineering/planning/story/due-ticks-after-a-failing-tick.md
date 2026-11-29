---
format: aep.planning-md/3
id: story:due-ticks-after-a-failing-tick
kind: story
status: draft
title: The ticks due in one call all run when one of them fails
relations:
- serves: vision:spindle
- informed_by: story:periodic-bindings-in-run
revision: 1
---
# The ticks due in one call all run when one of them fails

## Outcome

`Host::run_due` completes every tick it took in one call even when one of them fails. Today the
loop stops at the first failing tick (`self.timer.complete(&tick)?; settled?;`,
`crates/spindle-host/src/host.rs`), so the other ticks taken in that call stay open and their
bindings never tick again; since wave 46 the served run logs an `advance` error and goes on
(`crates/spindle-cli/src/serve.rs`), so those bindings stop with nothing else said.

## Why

Found by wave 46's adversary on `story:periodic-bindings-in-run` (finding 5, pre-existing). Not
reached by a case yet: it needs two bindings due in the same call and a runaway or channel error.
