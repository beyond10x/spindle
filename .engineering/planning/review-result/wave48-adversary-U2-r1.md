---
format: aep.planning-md/3
id: review-result:wave48-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 48 U2
relations:
- reviews: story:deploy-launches-any-model
revision: 1
---
U2 adversary round 1 (deploy-launches-any-model), cases at 3f204818a on adv/w48-u2: CONFIRMED.
F1 warning, introduced, cli.rs:848: the Deploy help promises an instance answers causes bound to an [http.<name>] call; at d95ca34dc such an instance exits 1. Case adversary_w48_u2::a_deployed_instance_whose_cause_is_bound_to_a_call_runs. Resolves once U1 (caa6ca01d) is merged beneath U2 (D3 merge order); checked at the wave merge.
F2 note, pre-existing, control.rs:785: an instance that exits at start shows only Exited, no exit code or stderr; its console is deleted with deploy's work dir. Draft story at close.
Departure (samples on /api/stream): does not weaken the case.
