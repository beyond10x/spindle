---
format: aep.planning-md/3
id: review-result:wave49-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision (design critic, round 1, wave 49)

1. blocker, run-reads-cloudspec-environment (:9, :138-144): reads /livez 200 created by probes-answer-without-a-caller; informed_by -> depends_on.
2. blocker, spec-inputs-through-symlinks (:91-99): D5's once-per-file dedup is a second departure from ESS (ESS walk dedups directories only; ess 0.99.14 refuses the ConfigMap layout without a manifest with duplicate_declaration); state and justify or drop.
3. blocker, spec-inputs-through-symlinks (:67-74, :89-99): D1 options incomplete; split by form (walk vs manifest), add option D (align only the walk with ESS now), say per ESS answer what spindle does.
4. warning, command-input-decimal-text (:121-126, :199): wire is private in spindle-ingress (lib.rs:94); name the export or a shared home.
5. warning, command-input-decimal-text (:101-116): string input departs from ESS's interpreter (Primitive::admits takes Decimal as Number only); state it with its reason; conformance comparison cases keep numbers.
6. warning, view-filter-on-optional-field (:66-72): the guard hint is right only when the comparison is the whole filter or a top-level all conjunct; an any filter would lose rows; limit the hint, add an any case.
Out of lane: run-reads D3 keeps two headers while cloudspec ess.rs:308 promises one header carrying the secret.
