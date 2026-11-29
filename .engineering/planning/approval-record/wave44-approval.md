---
format: aep.planning-md/3
id: approval-record:wave44-approval
kind: approval-record
status: accepted
title: Wave 44 hands instances their listeners and times bindings, external causes and ticks
relations:
- decides: story:control-binds-instance-listeners
- decides: story:binding-external-timer-durations
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T10:52:44Z", actor: "human:operator", revision: 2}
---
Wave 44 is approved with two stories, one unit each:

- U1 `story:control-binds-instance-listeners`: the control process binds each instance's link and
  ingress listeners and hands the open sockets to the process it launches, so no other process can
  take a planned address before the instance serves on it.
- U2 `story:binding-external-timer-durations`: duration histograms for a binding's delivery, an
  external cause's answer and a periodic tick's lag, labelled with the model's vocabulary; the
  sending instant travels as an optional envelope field.

Approved by the operator under the standing rule that wave scope from accepted epics with budget
fixes first is the coordinator's to decide. U1 is the test-reliability fix and goes first. Taking
U1 is recorded as no change of architecture: the processes and their interfaces stay, only how a
planned port is passed to a launched process changes.

Plan critics: round 1 asked for revisions in all four lanes (5 blockers, 10 warnings), all fixed;
round 2 approved parallel safety and raised 3 warnings in acceptance, design and scope, fixed
without a third round. U1 merges first; U2 merges the wave branch with U1 in it before its gate.

Release 0.38.0 follows the wave.
