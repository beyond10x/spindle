---
format: aep.planning-md/3
id: story:deploy-shows-why-an-instance-exited
kind: story
status: draft
title: deploy shows why an instance exited
relations:
- serves: vision:spindle
- informed_by: story:deploy-launches-any-model
revision: 1
---
# deploy shows why an instance exited

## Outcome

An instance that `deploy` launched and that ended shows on `/api/deployment` and in the console the exit status it ended with and the last lines it wrote to stderr, and its console log is kept after deploy stops.

Today `Control::reap` (`crates/spindle-control/src/control.rs:781-793`) moves an ended instance to `Exited` with no detail: the exit status from `wait` is dropped, and the instance's console log is removed with deploy's work directory. An instance that refuses its specification at start (exit 1 before it listens) is indistinguishable from one stopped by a signal.

Found by the adversary of wave 48 (story:deploy-launches-any-model, finding F2, pre-existing).

## Acceptance

- An instance that exits 1 at start shows `Exited` with status 1 and its last stderr line on `/api/deployment`.
- An instance stopped by SIGTERM shows `Exited` with signal 15.
- The console log of an ended instance is readable after deploy stops, at a path the run help names.
