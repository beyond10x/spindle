---
format: aep.planning-md/3
id: review-result:wave44-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 44 U1
relations:
- reviews: story:control-binds-instance-listeners
revision: 1
---
Adversary, wave 44 U1 (story:control-binds-instance-listeners), round 1, on 44615f339; cases at c633b3138 (adv/w44-u1).

Verdict: NEEDS-CHANGE. Cases executed 91 -> 99, red 1.

1. Blocker (introduced). crates/spindle-target/src/process.rs:212: rustix 1.1.6 compiles socket_acceptconn out on Apple; cargo check -p spindle-target --target aarch64-apple-darwin fails (E0425), so the macOS CI job would go red. Fixed in round 2.
2. Note (introduced, judged infeasible). crates/spindle-control/src/control.rs:173: plan() holds two listeners per network-reached instance until launch; under a soft limit of 1024 descriptors a placement of 520 instances fails with EMFILE. Red case adversary_w44_u1::a_placement_of_more_instances_than_half_the_descriptor_limit_is_planned. Fixed in round 2.
3. Note (introduced). cli.rs:738-741, cli.md:170: the play --component help says deploy sets both descriptor variables (only network-reached components get SPINDLE_INGRESS_FD), the typo 'gives exits 1', and 'both addresses' for a descriptor that is not a socket. Fixed in round 2.

Also: target::two_handed_listeners_keep_their_descriptors does not build the swap layout its comment claims (descriptor 3 is taken in a nextest process); listeners_on_3_and_4_cross_over_in_the_child now does.
