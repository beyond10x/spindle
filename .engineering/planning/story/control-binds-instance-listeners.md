---
format: aep.planning-md/3
id: story:control-binds-instance-listeners
kind: story
status: draft
title: The control process binds each instance's listeners and hands them over
relations:
- serves: vision:spindle
revision: 2
---
## Outcome

The control process binds each instance's ingress and link listener itself and hands the open
socket to the instance it launches, so no other process can take the address between the choice of
a port and the bind. A forced collision on an address the control process chose no longer fails a
deployment.

## Why

`crates/spindle-control/src/control.rs:158` `free_address` binds port 0, drops the listener and
passes the port to the instance, which binds it later. On 2026-11-28 a test that bound that address
during a 1 s start delay made `pad-0` exit on `AddrInUse` and show `Exited`, 11 of 11 runs
(`story:control-test-deadlines-under-the-kill`, `## Notes`). That is a possible cause of the
60.007 s kill of `control::a_view_is_answered_through_the_instance_ingress` in Gate run
46163083185. With 8 test threads, parallel control tests choose ports from the same ephemeral range.

## Acceptance

- `a_taken_ingress_address_fails_naming_the_exit_and_the_bind` is rewritten to expect the
  deployment to answer through `pad-0`'s own ingress despite the forced collision, and is green.
- The same holds for a forced collision on a link listener.
- A launched instance that was handed a socket binds nothing itself; `b10x-spindle play
  --component` without a handed socket binds as today.
- Each test ends within 60 s; no PostgreSQL-lane test.

## Notes

A backlog draft from wave 36's U1 finding. It enters no wave until accepted. It changes how the
control process and its instances fit together (`spindle-target` keeps the socket open across the
launch, `spindle-ingress` builds a listener from a bound socket, `spindle-cli play --component`
takes it as a setting). Alternatives considered by the unit: relaunching an instance that exits
during startup on a new address (changes supervision); choosing ports outside the kernel's
ephemeral range (does not survive a forced collision).
