---
format: aep.planning-md/3
id: review-result:wave44-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (4 blockers, 1 warning). Read at 77d4de07a.

story:control-instance-port-bound-by-the-instance
1. Blocker. It claims the outcome of the existing backlog draft
   `story:control-binds-instance-listeners`, and neither it nor the wave page names that draft.
2. Blocker. No acceptance claims "a test binds the port the control process would hand out before
   the instance starts, and the deployment still comes up"; the case that asserts the opposite,
   `a_taken_ingress_address_fails_naming_the_exit_and_the_bind` (control.rs:687), is not named for
   rewriting.
3. Blocker. The outcome hands the ingress socket to every process instance, but D4 gives
   `spindle-control-fixture` only its link listener; the fixture's ingress bind
   (`Listener::bind_guarded`, spindle-control-fixture.rs:110) is claimed by nothing.
4. Warning. The draft had the instance bind and report its address; the plan has the control
   process bind and hand the socket over, with no decision recording the change.

story:binding-external-timer-durations
5. Blocker. D3 labels the new families `component`, `binding` and D4 `component`, `command`,
   `source`, while the epic promises one label vocabulary read from the model (`domain`,
   `component`, `kind`, `name`), which the store and view histograms already carry
   (metrics.rs:201, :249).
