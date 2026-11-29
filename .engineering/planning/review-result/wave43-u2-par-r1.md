---
format: aep.planning-md/3
id: review-result:wave43-u2-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: needs-revision (1 warning).

1. This story and wave 44's `story:control-binds-instance-listeners` both add a line at the end of
   `CHANGELOG.md` `[Unreleased]` `### Fixed`; wave/44 forked at 77d4de07a before this story
   existed, so the lines meet when wave/44 takes main after wave 43. The wave page said this story
   shares only `CHANGELOG.md` with wave 43's U1. Fixed with an ordering note: wave 44's line goes
   after this story's when wave/44 merges main.

No other collision: `probe.rs` builds a `Catalogue` and a `Record::Command` that
`story:binding-external-timer-durations` only extends; `story:control-binds-instance-listeners`
leaves `LaunchPlan` and the VM launchers untouched.
