---
format: aep.planning-md/3
id: review-result:wave48-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 48 U1
relations:
- reviews: story:run-component-answers-external-causes
revision: 1
---
U1 adversary round 1 (run-component-answers-external-causes), cases at ddb31218f on adv/w48-u1: CONFIRMED, 1 red.
W1 warning, introduced, component.rs:266-308: run --component blocked in an external call ignores SIGTERM until the call returns (up to 30 s), past the launcher's 5 s grace (process.rs:86); a deploy stop SIGKILLs it, leaving the state directory and waiting requests. Case adversary_w48_u1::sigterm_during_a_call_exits_within_the_launchers_grace.
N1 note, introduced, component.rs:581: split ingress answers view reads on the command thread, so a read waits behind a call; the served help says a read does not wait.
Green: a cause reached through a link asked once; a call slower than a peer's settle fails only that request; a call that never answers times out and the pair runs on.
