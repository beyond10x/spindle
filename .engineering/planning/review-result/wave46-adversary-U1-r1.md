---
format: aep.planning-md/3
id: review-result:wave46-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 46 U1
relations:
- reviews: story:periodic-bindings-in-run
revision: 1
---
U1 adversary round 1: findings cover 140e7b7ae; cases d38d5d3db on adv/w46-ticks, merged into unit/w46-ticks as 3a8296f20. Verdict NEEDS-CHANGE; executed 861 -> 870, red 3.

Red cases:
- ticks::tests::adversary_w46_u1::adversary_each_field_without_a_setting_is_named
- ticks::tests::adversary_w46_u1::adversary_a_value_not_of_the_field_type_does_not_parse
- adversary_w46_u1::adversary_refused_ticks_do_not_fill_the_dead_letters

Findings:
1. ticks.rs:137 warning NEEDS-CHANGE introduced: contexts stops at the first missing field; a binding missing two fields names only the first.
2. ticks.rs:162 warning NEEDS-CHANGE introduced: field_value accepts any JSON for a non-String field (true, "3", 3.5, {} for Integer); Host::start checks presence only.
3. spindle-host/src/host.rs:2993 (from serve.rs:738) warning CONFIRMED introduced: each refused tick is stored as a dead letter; a served rally run with the setting and no open match adds one a second.
4. serve.rs:1103 note INFEASIBLE introduced: ticked does not empty take_escalated / take_unkept as the request path does (serve.rs:866, :903).
5. spindle-host/src/host.rs:2432 note INFEASIBLE pre-existing: run_due stops at the first failing tick, other ticks taken in that call stay open; served run goes on after an advance error (serve.rs:740).
6. website/docs/examples/rally.md:129 note CONFIRMED introduced: page says run --component's MatchState matches a served run after the same commands; both tick on the wall clock now.

Green attacks: newtype chains to String, JSON text for String kept, empty = unset, wait bounds, --stdin/--scenario/--clock refused with --component, drain skips due, D4 ordering, D6 both forms, reset keeps bindings, one due for all loops.
