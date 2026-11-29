---
format: aep.planning-md/3
id: review-result:wave44-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: needs-revision (1 warning, no blocker). Read at 77d4de07a.

1. D1 of story:binding-external-timer-durations adds a field to `Envelope`, which breaks the
   `Envelope { .. }` literal in `crates/spindle-cli/tests/spindle-cli/processes.rs:514`, so that
   story edits `processes.rs`, where story:control-instance-port-bound-by-the-instance adds its
   inherited-listener case. Neither body, scope nor the wave page named the shared file.

Notes outside the lane, passed on: `a_taken_ingress_address_fails_naming_the_exit_and_the_bind`
(control.rs:683-716) expects the port race and fails after U1, and U1's body did not name it;
U2's scope omits the `Envelope` literals in `crates/spindle-channel/src/tcp.rs:298` and
`crates/spindle-channel/tests/spindle-channel/adversary.rs:387`; U2's "not by a network call"
contradicts the external-cause sources `call` and `unanswered` in `docs/design/spindle.md:430`.

Checked and correct: the control test file (U1 at 683-716 and 934, U2 at 838), `CHANGELOG.md`
(`### Added` and `### Fixed` both exist under `[Unreleased]`), the generated projections (U2's
alone).
