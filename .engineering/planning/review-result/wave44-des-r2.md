---
format: aep.planning-md/3
id: review-result:wave44-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (1 warning, no blocker). Round-1 findings 1-3 resolved, 4 partly.

1. story:control-binds-instance-listeners D3 moved each socket up with `fcntl(F_DUPFD, 5)`, which
   creates the copy without close-on-exec, so the copies on 5 and higher would stay open in the
   launched program against the acceptance line "no descriptor of the parent beyond 0-4". Fixed:
   D3 names `F_DUPFD_CLOEXEC` (rustix `fcntl_dupfd_cloexec`); `dup2` onto 3 and 4 clears the flag
   on those two only.

Checked: the `depends_on` edge to story:control-process-metrics leaves the graph without a cycle
(27 edges walked); D2's `Clock::wall` exists and `spindle-host` already depends on `spindle-timer`;
D4's three close cases match control.rs:521-532, :539 and :576-582. Note passed on: the
`Sender::flush` callers in the spindle-channel tests (added to U2's scope).
