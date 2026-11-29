---
format: aep.planning-md/3
id: story:run-component-answers-external-causes
kind: story
status: draft
title: run --component answers the external causes its environment binds
relations:
- serves: vision:spindle
- decomposes: epic:split-run
- depends_on: story:run-one-component
revision: 1
---
# run --component answers the external causes its environment binds

## Outcome

`b10x-spindle run --component` runs a component whose external cause the environment binds to an
`[http.<name>]` call (or answers by default), as a served `run` does: the cause is answered through
the call and the command runs. Today `Host::component` builds the host with no decider
(`crates/spindle-host/src/host/component.rs:482`), so the process exits 1 before it listens,
"this host answers no external cause".

## Why

Found by wave 45's adversary on `story:run-one-component` (case
`adversary_w45_u2::a_cause_bound_to_an_http_call_runs_split`): a specification the served `run`
serves is refused by `run --component`, so "any specification" holds only for specifications
without a bound external cause. The fix needs `spindle-host`, which `story:run-one-component` D2
leaves unchanged; wave 45 names the refusal in the help instead. `story:deploy-launches-any-model`
would inherit the refusal. Filed by the coordinator on 2026-11-29.

## Open

- Whether `Host::component` takes the decider the served run builds, or `run --component` builds
  one from the environment's `[http.*]` tables itself.
- Whether `--answer-default` and `--decisions` stop conflicting with `--component` with it.
