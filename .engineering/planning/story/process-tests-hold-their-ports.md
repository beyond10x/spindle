---
format: aep.planning-md/3
id: story:process-tests-hold-their-ports
kind: story
status: implemented
title: The process tests hold the ports they hand a child
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_processes2.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w39_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/processes.rs
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T02:20:34Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T02:20:34Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T04:21:09Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

The process tests in `crates/spindle-cli/tests/spindle-cli/processes.rs` and
`adversary_processes2.rs` hold the ports they hand to a child until the child binds them, as
`adversary_processes.rs` does since wave 30 (`host_of` and `ports`, `adversary_processes.rs:78-120`),
so no other process can take a port between its choice and the child's bind.

## Why

Found by wave 30's U8 adversary (head 48e150dc): `free_addresses` at `processes.rs:59-68` and
`adversary_processes2.rs:45-53` binds port 0 and drops the listener when it returns, before the
child binds the port: the race that made the slow-peer connect test fail under load before wave 30.
Since wave 30's correction round a self-connection is closed with a reset and retried
(`crates/spindle-host/src/host/component.rs:567-588`), so it costs a retry; the race with another
process taking the port is unchanged.

## Acceptance

- `processes::a_match_between_three_processes_ends_with_a_winner`,
  `processes::a_component_process_without_its_peers_is_refused` and
  `processes::a_component_process_reports_telemetry_when_given_an_endpoint` hand their children
  ports from a loopback host of the case's own (`127.53.2.n`); the telemetry case's stand-in table
  stays on `127.0.0.1`.
- `adversary_processes2::three_processes_print_every_tick_one_process_plays_on_a_slow_clock` and
  `adversary_processes2::end_from_a_player_does_not_end_the_table_before_a_winner` do the same on
  `127.53.3.n`; the stand-in west stays held on `127.0.0.1`.
- `processes::a_child_binds_its_case_host_while_the_port_is_held` and
  `adversary_processes2::a_child_binds_its_case_host_while_the_port_is_held`: with
  `127.0.0.1:P` held by the test, binding it again fails and the child started on
  `127.53.x.n:P` prints its listening line, as the second half of
  `adversary_processes.rs:490-511` does.
- `processes::each_process_case_listens_on_a_loopback_host_of_its_own` and
  `adversary_processes2::each_case_listens_on_a_loopback_host_of_its_own` fail when two cases of a
  file share a host, as the first half of `adversary_processes.rs:458-488` does.
- The two modules pass 20 runs in a row through the pool, with `uptime` recorded before each run.
- Each changed test runs under 60 s; a test over 5 s is named with its time in the unit's report.

## Accepted additions

The coordinator accepted one change the filed story did not ask for, in the same two files: the
waits of each case come under the runner's 60 s kill (`.config/nextest.toml`), so a slow match
fails naming its bound instead of being killed. Today `MATCH_WITHIN` is 120 s
(`processes.rs:25`) and 180 s (`adversary_processes2.rs:27`), so those bounds never fire.

- In `processes.rs`, a case's sequential waits are summed: `MATCH_WITHIN` (`:146`, `:230`) plus the
  30 s waits for each player at `:179`, the 30 s wait at `:265` and the 30 s deadline at `:322`, each
  in the case that runs it. A compile-time assert, like `adversary_processes.rs:31-42`, holds each
  case's sum under 60 s.
- In `adversary_processes2.rs`, the same for `MATCH_WITHIN` (`:258`), the 30 s deadline at `:347`,
  the player deadline at `:380` (60 s today, equal to the kill, lowered under it), the 20 s link
  deadline at `:399` and the 5 s wait at `:404`; each case's sum is under 60 s by a compile-time
  assert.

## Scope

Derived 2026-11-29 by `story-scoper` at 9e4fdd80f. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** the `spindle-cli` integration tests, the two process modules only — cited
- **Files:** `crates/spindle-cli/tests/spindle-cli/processes.rs:59-68` (`free_addresses`, called at
  :125, :260, :307) — cited
- **Files:** `crates/spindle-cli/tests/spindle-cli/adversary_processes2.rs:45-53` (`free_addresses`,
  called at :215 via `three`, and at :330) — cited
- **Symbols:** `free_addresses`; the pattern to copy is `host_of` and `ports`/`Ports` at
  `crates/spindle-cli/tests/spindle-cli/adversary_processes.rs:78-120`, plus `CASES` at :60-75 — cited
- **Read, not edited:** `crates/spindle-cli/tests/spindle-cli/adversary_processes.rs` (D1 A keeps a
  copy of the helper in each file) — inferred
- **Documents:** none; the change is test-only and no document names these helpers — inferred
- **Would collide with:** any unit that edits `processes.rs` or `adversary_processes2.rs`, or that
  takes loopback hosts in `127.53.2.0/24` or `127.53.3.0/24` (taken today: `127.53.0.n` in
  `adversary_processes.rs:84-89`, `127.54.35.n` in `adversary_w35_u1.rs:47`, and `127.53.1.8` as a
  connect target only in `crates/spindle-host/tests/spindle-host/adversary_w30_u8.rs:364`) — inferred
- **Safety fact:** on Linux, holding `127.0.0.1:P` does not stop a child from binding
  `127.53.x.n:P`, and a connect to `127.53.x.n` leaves from `127.0.0.1`, so it cannot reach
  itself; `each_case_listens_on_a_loopback_host_of_its_own` checks this at
  `adversary_processes.rs:490-511`. The launcher passes `plan.listen` unchanged
  (`crates/spindle-target/src/process.rs:255`), and the only loopback check is on ingress
  (`crates/spindle-cli/src/component.rs:252`), which these tests do not set — unproven
- **Neighbour:** `story:control-binds-instance-listeners` (draft, not in this wave) fixes the same
  drop-then-bind in `crates/spindle-control/src/control.rs:158-162`; no shared file, and its
  acceptance keeps a bind without a handed socket, so this story's approach stays valid — cited

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29.

- D1 helper: a copy of `host_of` and `ports` in each of the two files, as `adversary_w35_u1.rs:41-58`
  did; no shared module, `main.rs` untouched.
- D2 hosts: `127.53.2.n` for `processes.rs`, `127.53.3.n` for `adversary_processes2.rs`.
- D3 each file gets its own `CASES` list and a structural test; in `processes.rs` the list covers
  only the cases that start processes.
- D4 the match bounds come under the 60 s kill in this unit, with the compile-time assert (see
  Accepted additions).
- D5 the 20 runs go through `slot` (the cargo shim), `uptime` recorded before each; no load
  generator and no load threshold (critics round 1).

## Delivered

Wave 39, unit U1, merged into wave/39 at a42af87b7 (unit 112b17fed, adversary 353422f36). Adversary round 1 confirmed the unit with no red case and added 5 guard cases.

Changed from the plan, during the wave:

- The adversary's cases (`adversary_w39_u1.rs`) close three gaps the structural tests let through: a case that drops its ports early, a case behind a second test attribute, a case that launches its child through a helper.
- 20 of 20 runs of the process tests through the pool were green; the slowest case took 1.46 s.
