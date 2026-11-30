---
format: aep.planning-md/3
id: review-result:wave49-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 49 U1
relations:
- reviews: story:probes-answer-without-a-caller
revision: 1
---
U1 adversary round 1 (probes-answer-without-a-caller), cases at 1f7128fa5 on adv/w49-u1: NEEDS-CHANGE, 1 red, probe exemption not broken.
W1 warning, introduced, cli.rs:540/649/670: the help of --observe, --drain and --max-connections described every request outside /__spindle/ as recorded or answered 503, which no longer held for /livez and /readyz. Case adversary_w49_u1::the_run_help_names_the_aliases_wherever_it_draws_the_prefix_line.
N1 note, introduced, surface.rs:1582/:1451: rustdoc of requiring_secret and proving_callers still promised the secret on every /__spindle/ route.
N2 note, introduced, release-linux-binary.sh:341: the release check never asked /readyz.
Green: 39 lookalike paths refused without the secret; a probe without the secret answers as with it; probes neither recorded nor counted; a templated root route loses only the exact aliases.
