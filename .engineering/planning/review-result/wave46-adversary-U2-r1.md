---
format: aep.planning-md/3
id: review-result:wave46-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 46 U2
relations:
- reviews: story:console-pages-specified
revision: 1
---
Adversary, round 1, on wave 46 U2 (story:console-pages-specified), at ae39eab8f; cases at 1620971b4.

Verdict: NEEDS-CHANGE. Cases executed 13 -> 19, red 1.

1. Warning, introduced. ess/domains/observe.yaml:771: ConsoleErrorRule.values is List<String>, so the schema accepts error values no enum has (bogus on a view page, 5xx on a view page, refused on a request page). Red: adversary_w46_u2.rs:295. Fixed in round 2: the values are typed by their enums, and ViewReadResult needs no root of its own.
2. Warning, introduced. The 13 console_pages cases passed four recorded derivation mutants (a duplicate command page, a short-name select, a label-less command rule picking spindle_command_duration_seconds, a view page without its error rule): console_pages.rs:368 collapses ids into a set, :584 checks label names and not values, :528 checks some view page, not each. Four green cases in adversary_w46_u2.rs now cover them.
3. Note, infeasible. models.count >= 1 reaches the schema only as x-ess-invariants, which validators ignore; the cargo cases catch it. An ess tooling limit shared by 9 schemas.
4. Note, introduced. The derivation copies the topology's external() and carries logic (topology.rs:267) instead of reading the topology.

Departures: ViewReadResult as a second root not accepted (it exists only because the values are untyped); component pages with 6 sections accepted (no ingress histogram carries component).

Held: swapped levels, a dropped carries filter, gauges in sections, a wrong model URL, a page naming a family; page order; determinism.
