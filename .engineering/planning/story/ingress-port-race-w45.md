---
format: aep.planning-md/3
id: story:ingress-port-race-w45
kind: story
status: draft
title: The split HTTP-cause case binds an ingress port no other test process can take first
relations:
- serves: vision:spindle
- informed_by: story:run-component-answers-external-causes
revision: 1
---
## Outcome

`spindle-cli` `adversary_w45_u2::a_cause_bound_to_an_http_call_runs_split` passes every run: the ingress address its child binds cannot be taken by another process between the case choosing it and the child binding it.

Found during wave 59 (U2's round 2 gate, 2026-12-01): one `task check` run failed the case with `b10x-spindle: serving the ingress of probe on 127.0.0.1:43513: Address already in use (os error 98)` (`adversary_w45_u2.rs:138`); the rerun passed. `free_ingress` (`adversary_w45_u2.rs:104`) binds `127.0.0.1:0`, reads the port and drops the listener, so the port is free for any other test process of the parallel step until the child binds it.

## Acceptance

- The case's ingress address is chosen so that no other process of the test step can bind it first: either the child binds `127.0.0.1:0` and reports its address on its listening line, or the case uses the held-port rule the multi-process cases of `run_component.rs` follow.
- A structural case lists the test files that bind `127.0.0.1:0` and drop the listener before a child binds the port, and fails while any remains outside a stated allowance (43 test files under `crates/*/tests` bind `127.0.0.1:0` at 0fc22547; how many drop the listener first is not yet counted).

## Scope

- `crates/spindle-cli/tests/spindle-cli/adversary_w45_u2.rs`: `free_ingress` and its callers.
- Other test files with the same pattern, as the count in Acceptance finds them.
