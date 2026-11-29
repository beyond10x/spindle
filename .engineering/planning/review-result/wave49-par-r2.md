---
format: aep.planning-md/3
id: review-result:wave49-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision (parallel-safety critic, round 2, wave 49)
Round-1 findings 1-8 resolved.
1. blocker, cloudspec (:124-135, :266-267, :237-239): how the secret header name reaches Surface is unstated; proving_callers is called at serve.rs:436, surface.rs:1303 and in 12 ingress test files (incl. health.rs, adversary_w31_u3.rs, which probes edits); listener.rs:1206 and :1172 need the name and are not scoped. Fix: state the API, e.g. builder Surface::secret_header(self, name) defaulting to SECRET_HEADER, proving_callers unchanged, no ingress test file edited; add listener.rs :1172, :1206.
2. warning, probes (:130, :202) and cloudspec (:177, :279): AGENTS.md shared (probes :38, :287; cloudspec :40), unstated. Fix: one line each, probes first.
3. warning, decimal (:238-242): the egress case names no file (mod line vs cloudspec's in spindle-cli tests main.rs); the new kernel fixture has no path (value-source adds related-subject in the same dir). Fix: name both.
4. warning, decimal (:243-247): cabinet.yaml (locker fixture) is also run by crates/spindle-cli/tests/spindle-cli/binding_shapes.rs:22 sending rent 12.5 (:172); assess and scope or state unaffected.
5. warning, probes (:103-108): status item 'HTTPS listener and client certificates' (status.rs:480-481) names /__spindle/live and /ready; scope it against cloudspec's insertion after :484, or say the texts are only the help and capabilities.md.
