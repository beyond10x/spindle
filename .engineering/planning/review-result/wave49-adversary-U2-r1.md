---
format: aep.planning-md/3
id: review-result:wave49-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 49 U2
relations:
- reviews: story:run-reads-cloudspec-environment
revision: 1
---
U2 adversary round 1 (run-reads-cloudspec-environment), cases at d628635b1 on adv/w49-u2: NEEDS-CHANGE, 4 red, all introduced.
F1 warning, surface.rs:1125: an empty caller header was refused naming the proxy's secret header. Cases an_empty_caller_header_is_refused_as_the_callers_header (ingress, cli).
F2 note, serve.rs:466: a caller header spelled the default named the default, not the configured, secret header.
F3 note, surface.rs:1595: hop-by-hop and framing names were accepted as the secret header. Case a_secret_header_no_proxy_can_carry_exits_1.
J1-J3 notes: the PostgreSQL and macOS lanes read CLOUDSPEC_ESS_* from the shell; the process launcher passed CLOUDSPEC_ESS_* to instances; the token variable with --stdin exited 1 and was ignored with --scenario.
Green: a configured secret header guards the run's routes and is named at start, the token never printed.
