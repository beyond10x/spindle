---
format: aep.planning-md/3
id: review-result:wave44-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 44
relations:
- reviews: story:control-binds-instance-listeners
- reviews: story:binding-external-timer-durations
revision: 1
---
Verdict: approve, no findings. Read at 77d4de07a.

The round-1 warning is resolved: `crates/spindle-cli/tests/spindle-cli/processes.rs` is named as
shared on the wave page, in both bodies and both scopes, and `scope-add.sh` adds it to both. The
shared files are the control tests, `processes.rs` and `CHANGELOG.md`; U1 merges first and U2
merges the wave branch with U1 in it before its gate. No acceptance read is produced inside the
wave; U2's `depends_on` edge to `story:control-process-metrics` is added.

Note passed on: D2 changes the signature of `Sender::flush`, which breaks callers in
`crates/spindle-channel/tests/spindle-channel/channel.rs:308`, `condition.rs:59` and
`telemetry.rs:105`, not named in U2's scope; no U1 file is affected.

The note is taken: the three spindle-channel test files are added to U2's scope.
