---
format: aep.planning-md/3
id: story:control-binds-instance-listeners
kind: story
status: implemented
title: The control process binds each instance's listeners and hands them over
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/component.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/adversary_w44_u1.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/processes.rs
- confidence: cited
  path: crates/spindle-control/src/bin/spindle-control-fixture.rs
- confidence: cited
  path: crates/spindle-control/src/control.rs
- confidence: cited
  path: crates/spindle-control/src/lib.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/adversary_w44_u1.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/control.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/descriptors.rs
- confidence: cited
  path: crates/spindle-control/tests/spindle-control/main.rs
- confidence: cited
  path: crates/spindle-ingress/src/listener.rs
- confidence: cited
  path: crates/spindle-target/Cargo.toml
- confidence: cited
  path: crates/spindle-target/src/bin/spindle-target-fixture.rs
- confidence: cited
  path: crates/spindle-target/src/lib.rs
- confidence: cited
  path: crates/spindle-target/src/process.rs
- confidence: cited
  path: crates/spindle-target/tests/spindle-target/adversary_w44_u1.rs
- confidence: cited
  path: crates/spindle-target/tests/spindle-target/main.rs
- confidence: cited
  path: crates/spindle-target/tests/spindle-target/target.rs
- confidence: cited
  path: website/docs/reference/cli.md
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T10:52:44Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T10:52:44Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-29T15:22:10Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
## Outcome

The control process binds each instance's ingress and link listener itself and hands the open
socket to the instance it launches, so no other process can take the address between the choice of
a port and the bind. A forced collision on an address the control process chose no longer fails a
deployment.

## Why

`crates/spindle-control/src/control.rs:158` `free_address` binds port 0, drops the listener and
passes the port to the instance, which binds it later. On 2026-11-28 a test that bound that address
during a 1 s start delay made `pad-0` exit on `AddrInUse` and show `Exited`, 11 of 11 runs
(`story:control-test-deadlines-under-the-kill`, `## Notes`). That is a possible cause of the
60.007 s kill of `control::a_view_is_answered_through_the_instance_ingress` in Gate run
46163083185. With 8 test threads, parallel control tests choose ports from the same ephemeral range.

Wave 43 saw `control::the_control_process_has_a_series_per_instance` wait its full 25 s with no
series from `pad-0` in 1 of 24 runs of the crate in parallel; its adversary named this race as the
suspected cause, not verified. A peer that cannot reach a dead instance retries for `LINK_WITHIN`
(30 s, `spindle-control-fixture.rs:25`), longer than the test's `STARTUP` (25 s).

Decided when planned (wave 44, against 77d4de07a):

- D1: the control process binds each planned address itself (`127.0.0.1:0`) and keeps the bound
  `TcpListener` until the instance is launched. The address in `SPINDLE_LISTEN` and in the
  setting `ingress` is that listener's local address, as today. This replaces wave 43's draft
  ("the instance binds its own port and the control process learns the address from it"): an
  instance that binds and reports would still leave the peers' addresses unknown until it starts.
- D2: this is not an architecture change. The processes, their settings (`SPINDLE_LISTEN`,
  `ingress`), `LaunchPlan` and the link and ingress protocols stay; only how a planned port
  reaches the instance changes, from a number to an open socket.
- D3: `LaunchPlan` (`spindle-target/src/launcher.rs:174-189`) stays unchanged. The
  `ProcessLauncher` takes the sockets beside the plan (a method that registers them for one
  instance id before `launch`). In the child it first moves every handed socket to a descriptor of
  5 or higher (`fcntl(F_DUPFD_CLOEXEC, 5)`, rustix `fcntl_dupfd_cloexec`, so the copies on 5 and higher close at exec), then copies each onto its fixed descriptor (`3` for the link
  listener, `4` for the ingress), clears close-on-exec on those two only, and sets
  `SPINDLE_LISTEN_FD=3` and `SPINDLE_INGRESS_FD=4`. Moving first keeps a socket that already sits
  on 3 or 4 (the plan loop binds the ingress before the link listener, `control.rs:257`, `:274`)
  from being overwritten by the other. The control process closes its copies once the child is
  spawned. The QEMU and Firecracker launchers are untouched: a guest binds inside its own network
  namespace on its own address.
- D4: the control process closes an instance's held listeners when placement refuses the instance
  (`control.rs:521-532`), when its target is not `process` (`:539`, which reaches the failed-launch arm), and when its launch fails
  (`:576-582`), so a peer given that address is refused at once, as today, instead of waiting in a
  queue nobody accepts.
- D5: `play --component` takes its link listener from `SPINDLE_LISTEN_FD` and its ingress from
  `SPINDLE_INGRESS_FD` when they are set, and refuses, naming the descriptor and both addresses,
  when a socket's local address is not the planned one. Without them it binds `--listen` and
  `ingress` as today, so a component started by hand is unchanged. The ingress is served through a
  new `spindle_ingress::Listener` constructor that serves an already bound listener, guarded as
  `bind_guarded` guards.
- D6: `spindle-control-fixture` takes both the same way: its link listener (`:74`) from
  `SPINDLE_LISTEN_FD` and its ingress (`Listener::bind_guarded`, `:110`) from
  `SPINDLE_INGRESS_FD`. Its `start_after_ms` delay still delays serving the ingress, on the held
  socket.
- D7: the wave 43 draft's line "an instance that cannot bind reports the error" is dropped: a process
  instance no longer binds its planned ports.
- D8: the descriptor handover is Unix-only, as the process launcher already is
  (`process_group`, `kill_process_group`).

## Acceptance

- `control::a_taken_ingress_address_fails_naming_the_exit_and_the_bind`
  (`crates/spindle-control/tests/spindle-control/control.rs:689`) is rewritten, as its own comment
  says, and renamed `control::a_taken_ingress_address_still_answers`: the test binds `pad-0`'s
  planned ingress address during its 1 s start delay; that bind fails with `AddrInUse` or succeeds,
  and in both cases the deployment answers through `pad-0`'s own ingress and `pad-0` is `Running`. Red on the
  current `free_address`, where `pad-0` exits on the bind.
- `control::a_taken_link_address_still_links`: the fixture's `start_after_ms` delays its link bind as
  well as its ingress, and `Control::link_address(instance)` (test-visible) gives `shelf-0`'s planned
  link address; the test binds it during the delay. Red on the current `free_address`, where
  `shelf-0` exits on the bind;
  `pad-0` links with `shelf-0` and the deployment answers.
- `control::tests::a_planned_address_stays_bound_until_its_instance_takes_it` (unit test in
  `crates/spindle-control/src/control.rs`): after planning, binding the planned `listen` and
  `ingress` addresses from the test fails with `AddrInUse`. Red on the current `free_address`.
- `control::tests::a_refused_instance_releases_its_addresses`: an instance placement refuses, one
  on a target that is not `process`, and one whose launch fails each leave their planned addresses
  free to bind once `deploy` returns.
- `target::two_handed_listeners_keep_their_descriptors`
  (`crates/spindle-target/tests/spindle-target/target.rs`): a link listener and an ingress
  listener handed to the `ProcessLauncher` for one instance, the ingress created first so the two
  sit on the descriptors the child must swap, are accepted on by the child on descriptors 3 and 4
  respectively (a connection to each address is answered by the child, naming which descriptor
  took it); the child's environment has `SPINDLE_LISTEN_FD=3` and `SPINDLE_INGRESS_FD=4`, and it
  holds no other descriptor of the parent beyond 0-4.
- `processes::play_component_serves_on_the_inherited_listeners`
  (`crates/spindle-cli/tests/spindle-cli/processes.rs`): `play --component` with
  `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD` links with its peer over the inherited link socket
  and answers a view over the inherited ingress socket; with a socket whose address differs from
  the planned one it exits non-zero naming both addresses.
- Each test of `spindle-control`, `spindle-target` and `spindle-cli` ends within 60 s.

## Shared files

In wave 44, U2 (`story:binding-external-timer-durations`) edits
`crates/spindle-cli/tests/spindle-cli/processes.rs` (the `Envelope` literal at `:514`, which its
new field breaks) and `crates/spindle-control/tests/spindle-control/control.rs:838`
(`FRAMED_FAMILIES`). This story adds its case to `processes.rs` and rewrites other functions of
`control.rs`. Both add a `CHANGELOG.md` line, this story under `### Fixed`. This story merges
first.

## Notes

A backlog draft from wave 36's U1 finding, taken into wave 44 (approval record `wave44-approval`). It changes how the
control process and its instances fit together (`spindle-target` keeps the socket open across the
launch, `spindle-ingress` builds a listener from a bound socket, `spindle-cli play --component`
takes it as a setting). Alternatives considered by the unit: relaunching an instance that exits
during startup on a new address (changes supervision); choosing ports outside the kernel's
ephemeral range (does not survive a forced collision).

Seen again on 2026-11-29 in wave 36's U1 runs, without a forced collision: in 2 of 100 runs of the
`spindle-control` suite `pad-0` exited at startup with "Peer shelf closed before the run ended"
(`a_late_ingress_fails_naming_the_step_and_the_instance_states`, `a_state_change_is_streamed`;
in the second, `pad-0` and `shelf-0` both `Exited` at 1.05 s). The cause is not settled; a race on
`shelf`'s link address is the candidate. U1's failure message now lists every instance with its
state and console end, so the next occurrence names `shelf-0`'s console. Until this story lands,
those two tests can fail on a Gate run at about that rate, each within its 45 s budget with a named
message.

Taken into wave 44 as U1 (2026-11-29), in place of the wave 43 draft
`control-instance-port-bound-by-the-instance`, which claimed the same outcome and was not filed.

## Scope

Derived 2026-11-29 by the wave 44 scoping pass against 77d4de07a (`wave/43` with
`story:control-process-metrics` merged). Every line is **cited** (read from the story or the
tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-control/src/control.rs`: `free_address` (`:158-162`) binds
  `127.0.0.1:0`, reads the port and drops the listener; the plan loop calls it for each instance's
  `ingress` (`:257`) and `listen` (`:274`); `Supervisor::launch` (`:502-584`) refuses on placement
  (`:521-532`), on a target that is not `process` (`:539`) and on a failed launch (`:576-582`),
  builds the `LaunchPlan` (`:552-566`) and passes the ingress address as the setting `ingress`
  (`:547-550`). Between `free_address` and the child's bind, any process on the host can take
  the port — cited
- **Files (launcher):** `crates/spindle-target/src/process.rs`: `ProcessLauncher::launch`
  (`:108-…`) spawns the child with `Command` in its own process group (`:145-151`), a Linux
  `pre_exec` (`:152-166`) and the environment of `launch_variables` (`:225-…`, `ENV_LISTEN` `:23`,
  `:253-257`); the inherited sockets are moved to 5 or higher and then onto 3 and 4 here — cited.
  `crates/spindle-target/src/launcher.rs` `LaunchPlan` (`:174-189`) is built as a struct literal
  in 20 files (VM launchers and their tests); D3 keeps it unchanged — cited
- **Files (instance):** `crates/spindle-cli/src/component.rs`: `play --component` binds its link
  listener at `listen` (`:129`) and its ingress through `ingress` (`:238-268`,
  `Listener::bind_guarded` `:265`); `crates/spindle-cli/src/cli.rs` `--listen` /
  `SPINDLE_LISTEN` (`:760`, doc `:716`) — cited
- **Files (ingress):** `crates/spindle-ingress/src/listener.rs` `Listener::bind` (`:409`),
  `bind_guarded` (`:420`), both through `serve(loopback(port), …)`; it gains a constructor that
  takes a bound `std::net::TcpListener` — cited
- **Files (fixture):** `crates/spindle-control/src/bin/spindle-control-fixture.rs`: the link
  listener at `:74` (binds `SPINDLE_LISTEN`, panics when it cannot), the ingress at `:110`
  (`Listener::bind_guarded`, after `start_after_ms`), `LINK_WITHIN` 30 s (`:25`) — cited
- **Tests:** `crates/spindle-control/tests/spindle-control/control.rs`
  (`a_taken_ingress_address_fails_naming_the_exit_and_the_bind` `:689`, rewritten; a new link
  collision case), `crates/spindle-control/src/control.rs` unit tests,
  `crates/spindle-target/tests/spindle-target/` (`target.rs`, `main.rs`),
  `crates/spindle-cli/tests/spindle-cli/processes.rs` (`:386` clears `SPINDLE_LISTEN`) — cited;
  the new case files — inferred
- **Documents:** `docs/design/spindle.md` where it describes how `deploy` launches an instance
  (inferred), `CHANGELOG.md` `### Fixed` — inferred
- **Not touched:** the QEMU and Firecracker launchers: their guest binds inside its own network
  namespace on its own address (`spindle-firecracker/src/lib.rs:899`), where no host process
  races it; `LaunchPlan`; the telemetry socket.
- **Would collide with:** `story:binding-external-timer-durations` (U2) edits
  `crates/spindle-control/tests/spindle-control/control.rs:838` (`FRAMED_FAMILIES`) and
  `crates/spindle-cli/tests/spindle-cli/processes.rs:514` (an `Envelope` literal its new field
  breaks); this story edits other functions of `control.rs` and adds a case to `processes.rs`.
  Both add a `CHANGELOG.md` line, this story under `### Fixed`, U2 under `### Added`. This story
  merges first.

## Delivered

Wave 44, unit U1, merged into wave/44 at 9db4c8fe1 (unit 44615f339, adversary merge 6f1300a55 of c633b3138, round 2 5cae2f6d7). The adversary's blocker: `spindle-target` did not build for macOS (`socket_acceptconn` is compiled out on Apple in rustix 1.1.6).

Changed from the plan, during the wave:

- The control process raises its soft descriptor limit to the hard limit before planning and refuses a placement whose listeners, the descriptors already open and a reserve of 64 exceed it (`ControlError::Descriptors`, naming the instance count, the descriptors needed and the limit): it now holds two listeners per network-reached instance until launch, so 520 instances failed with EMFILE under a soft limit of 1024.
- `SO_ACCEPTCONN` is checked off Apple only; on Apple a bound stream socket that is not listening at the planned address fails at its first `accept`.
- `deploy` sets `SPINDLE_LISTEN_FD` for every component and `SPINDLE_INGRESS_FD` only for one reached over the network.
- Outside the story's scope list, because the docs follow the code: the `play` and `deploy` help text, `website/docs/reference/cli.md`, three `AGENTS.md` rows, the `spindle-control` module doc, rustix `net` in `spindle-target`, a `listeners` mode of the target fixture.
- `ProcessLauncher` is no longer `Clone`: it holds sockets.
