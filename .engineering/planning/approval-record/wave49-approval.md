---
format: aep.planning-md/3
id: approval-record:wave49-approval
kind: approval-record
status: accepted
title: 'Wave 49 closes a Kubernetes consumer''s gaps: probes, environment, a stored reference, an Optional filter, Decimal text'
relations:
- decides: story:probes-answer-without-a-caller
- decides: story:run-reads-cloudspec-environment
- decides: story:value-source-through-a-stored-reference
- decides: story:view-filter-on-optional-field
- decides: story:command-input-decimal-text
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T20:40:19Z", actor: "human:operator", revision: 2}
---
Wave 49 takes `story:probes-answer-without-a-caller` (U1), `story:run-reads-cloudspec-environment` (U2), `story:value-source-through-a-stored-reference` (U3), `story:view-filter-on-optional-field` (U4) and `story:command-input-decimal-text` (U5), approved by the coordinator on 2026-11-29 under the owner's standing order that spindle keeps moving, ordered by a waiting consumer's gaps.

U1 serves `/__spindle/live`, `/__spindle/ready`, `/livez` and `/readyz` without a caller in every caller mode; the two aliases become reserved paths (breaking for a model route at them). U2 reads the `CLOUDSPEC_ESS_*` variables of a generated Kubernetes deployment as defaults for `run`'s flags, in the two-header trusted-caller shape the generator adopts, with a configurable secret header. U3 serves a value source read through a reference stored on the subject row, one hop, as ESS's interpreter reads it. U4 keeps a bare comparison on an absent `Optional` field refused, as ESS's interpreter does, and names the guarded form `{all: [defined(f), …]}` in the refusal. U5 reads a `Decimal` input as a decimal string or a number and writes every `Decimal` on the wire as a decimal string, ESS's wire form; the egress body format moves to `spindle-egress/2` (breaking for webhook receivers).

Plan critics, three rounds. Round 1 asked for revisions in all four lanes (blockers: a probe alias read without an ordering edge, a test-environment guard with no file, a symlink layout that left the manifest in place, and the symlink story's options against ESS). Round 2 left blockers on a configurable header with no API, a response case the runtime cannot mint, and an event without the field its cases read. Round 3 (acceptance and parallel safety) left one shared `AGENTS.md` line and warnings; all were fixed without a fourth round. `story:spec-inputs-through-symlinks` left the wave to wait for ESS.
