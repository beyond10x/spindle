---
format: aep.planning-md/3
id: review-result:wave49-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision, warnings only (design critic, round 2, wave 49)
Round-1 resolved.
1. warning, cloudspec (:124): secret header API unstated; proving_callers ~12 callers; Surface::proving checks the caller header against the constant (surface.rs:1474-1480); SurfaceError::Header prints the constant (:1118). Fix: additive builder, where the check runs, SurfaceError::Header carries the configured name, SECRET_HEADER default, one ingress-level case with a non-default header.
2. warning, probes (:88): router.rs:133 refuses every reserved path on a proving surface, so in-process (Node, wasm) /livez answers 403 while the listener answers 200. Fix: state route keeps refusing, read-only scope router.rs:122, :133, guard case.
3. warning, decimal (:142): egress body format stays spindle-egress/1 (egress.rs:50); docs out of scope (environment-and-admission.md:174-180, status.rs:502, cli.rs:255, egress.rs:5). Fix: decide /1 or /2 in D8; scope those; name the egress.rs:388 format case.
