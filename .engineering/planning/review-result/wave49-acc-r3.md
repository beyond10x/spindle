---
format: aep.planning-md/3
id: review-result:wave49-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision, warnings only (acceptance critic, round 3, wave 49)
Round-2 findings 1-8 resolved.
1. warning, decimal (:226-227): json!(12.50) spells 12.5 and json!(1e2) 100.0 under arbitrary_precision; build the Map by parsing text (parsed helper / serde_json::from_str); name how the locker IR is loaded (spindle_spec::load of the fixture path).
2. warning, decimal (:180-188): D9 omits AGENTS.md:40 and docs/design/spindle.md:433; add a check that status.rs, README.md, egress.rs and environment-and-admission.md no longer hold spindle-egress/1.
3. warning, view-filter (:130-131, :147-150, :132): glued bullet; scope says five new views, acceptance adds six; READS is view_field_filters.rs:55, constants :35-51.
4. warning, cloudspec (:265-266): run --help names eight variables, but SYSTEM, DOMAIN, TRUSTED_CALLER_HEADER map to no flag; name the help text listing them (run after-help) or narrow the case to five.
