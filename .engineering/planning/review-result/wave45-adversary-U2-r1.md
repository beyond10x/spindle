---
format: aep.planning-md/3
id: review-result:wave45-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 45 U2
relations:
- reviews: story:run-one-component
revision: 1
---
Adversary, wave 45 U2 (story:run-one-component), round 1, on bc1db1187; cases at f378c3b83 (adv/w45-u2).

Verdict: NEEDS-CHANGE. Cases executed 41 -> 50, red 2.

1. Warning (introduced). crates/spindle-host/src/host/component.rs:482: run --component exits 1 'this host answers no external cause' on a specification whose external cause the environment binds to an [http.<name>] call, which the served run serves; the help (cli.rs:298-320) does not name that refusal. Decided: out of this story (it needs spindle-host, D2); the help names the refusal, the case asserts it, and story:run-component-answers-external-causes is filed as a draft.
2. Note (introduced). cli.rs:1235-1244: --link-within and SPINDLE_SETTING_LINK_WITHIN are parsed for a run without --component; a value of 0 exits 2 though the help says it is ignored. Fixed in round 2.
3. Note (introduced). component.rs:289: while run --component links, /__spindle/ready answers 200 ready true though commands are held. Fixed in round 2.
4. Note (introduced). component.rs:284, :114: a request held while linking gets an empty reply when the link bound runs out (the listener is dropped, not closed); the served run answers 503. Fixed in round 2.
5. Note (introduced). run_component.rs:38: the bound asserted for rally_split_matches_one_process leaves out served_rally's 30 s wait and the 5 s stop grace (worst case about 85 s). Fixed in round 2.

Attacked, not broken: play --component after the refactor; the 29 conflicting flags; SIGINT/SIGTERM 130/143 while linking and connecting; the link bound naming the peer; the token and Host check before linking; a closed link either way; the state directory removed on SIGTERM; [seed] refused; D1.
