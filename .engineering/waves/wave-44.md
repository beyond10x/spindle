# Wave 44

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. Both stories serve vision:spindle.

Integration branch `wave/44`, forked from `wave/43` at 77d4de07a, before wave 43 took two test-fix
stories (U2 and U3 of wave 43); it merges main after wave 43's release. The scoping pass
read 77d4de07a (`wave/43` with `story:control-process-metrics` merged); every line number in the
stories is read there. Release 0.38.0 follows this wave: it changes the product.

## Selection

`epic:runtime-observability-depth` is still draft. As in waves 38 to 43, the coordinator picked
the wave under the standing rule: test-reliability and test-budget gaps first, then the next step
of the observability chain.

- `story:control-binds-instance-listeners` (U1): the backlog draft from wave 36's U1 finding. A
  port race in `deploy`'s planning failed a forced-collision test 11 of 11 times and is the
  suspected cause of a 1-in-24 wait failure of a control test in wave 43; the fix also closes the
  race for real deployments. Wave 43's adversary filed the same outcome as a new draft; this story
  takes its place, and the new draft was not filed. Its D2 records why the socket handover is no
  architecture change.
- `story:binding-external-timer-durations` (U2): the next step of the epic; `story:queue-families`
  depends on it. Its sending instant is an optional `Envelope` field (D1), so a peer of an older
  release still delivers. It `depends_on` `story:control-process-metrics` (wave 43).

Left out:

- `story:queue-families`: it depends on U2 and edits the same `endpoint.rs`, `spindle-timer` and
  `metrics.rs` lines.
- `story:telemetry-binding-per-vm-instance`: `deploy` launches no VM or vsock target in this build
  (`crates/spindle-control/src/control.rs:539`, `"this build launches no {other} target"`), so the
  binding it fixes cannot be reached yet.
- `story:telemetry-frame-capacity`: its design is open (wave 41).
- `story:component-process-observe`: it depends on `story:run-one-component`, which is draft.
- `story:egress-tests-steady-under-load`: stale. The egress webhook already waits through
  `wait_within` (`crates/spindle-cli/tests/spindle-cli/egress.rs:100-103`), and its "60 s" bound
  contradicts the PostgreSQL lane's 15 s per-test kill; it needs a rewrite before a wave takes it.

Each story was scoped by one scoping pass. Its `## Scope` holds its surface.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:control-binds-instance-listeners` | `crates/spindle-control/src/control.rs` (`free_address` `:158-162`, the plan loop `:257`, `:274`, `Supervisor::launch` `:502-584`), `crates/spindle-target/src/process.rs` (`launch` `:108-…`, `launch_variables` `:225-…`), `crates/spindle-cli/src/component.rs` (`:129`, `ingress` `:238-268`), `crates/spindle-ingress/src/listener.rs` (`:409-421`), `crates/spindle-control/src/bin/spindle-control-fixture.rs` (`:74`, `:110`), the target, control and cli tests (`processes.rs`), `CHANGELOG.md` `### Fixed` |
| U2 | `story:binding-external-timer-durations` | `crates/spindle-channel/src/model.rs` (`Envelope` `:35-52`), `crates/spindle-channel/src/endpoint.rs`, the `Envelope` literals (`spindle-channel/src/tcp.rs:298`, `spindle-channel/tests/spindle-channel/adversary.rs:387`, `spindle-cli/tests/spindle-cli/processes.rs:514`), `crates/spindle-host/src/host.rs` (`advance` `:2336`, `flush` `:2736`, `:3018`), `crates/spindle-host/src/host/component.rs` (`deliver` `:759`), `crates/spindle-host/src/decisions.rs`, `crates/spindle-cli/src/decisions.rs`, `crates/spindle-cli/src/calls.rs`, `crates/spindle-timer/src/lib.rs`, `crates/spindle-telemetry/src/catalogue.rs`, `crates/spindle-telemetry/src/port.rs`, `crates/spindle-ingress/src/observe/metrics.rs`, `ess/fixtures/observe/metrics/families.json`, `ess/domains/observe.yaml` and its projections, `crates/spindle-control/tests/spindle-control/control.rs:838`, the host, telemetry and cli tests, the observe docs, `CHANGELOG.md` `### Added` |

The two units run side by side. Shared files:

- `crates/spindle-control/tests/spindle-control/control.rs`: U2 edits `FRAMED_FAMILIES` at `:838`;
  U1 rewrites `a_taken_ingress_address_fails_naming_the_exit_and_the_bind` (`:689`) and adds a
  link-collision case.
- `crates/spindle-cli/tests/spindle-cli/processes.rs`: U2 updates the `Envelope` literal at `:514`;
  U1 adds `play_component_serves_on_the_inherited_listeners`.
- `CHANGELOG.md`: U1 under `### Fixed`, U2 under `### Added`.

`crates/spindle-cli` is touched by both in different source files (U1 `component.rs`, U2
`decisions.rs`, `calls.rs`); `crates/spindle-ingress` too (U1 `listener.rs`, U2
`observe/metrics.rs`). U1 merges first; U2 merges the wave branch with U1 in it before its gate.

## Added during the wave

- U3, `story:qemu-exit-report-interleaved`, on the operator's order of 2026-11-29 after the
  Firecracker VM job of PR 129 failed one QEMU case: a kernel message landed inside the guest
  init's exit report, and the launcher read no exit from a guest that exited 0. It is the day's
  third VM failure. The fix is in the two launchers' parse of the console (`crates/spindle-qemu`,
  `crates/spindle-firecracker`) and one pure function in `crates/spindle-target`; no unit of wave
  44 or wave 45 touches those crates' files, and U1's change to `crates/spindle-target/src/lib.rs`
  is merged. U3 branches from `wave/44` with U1 and U2 merged (aaa03cb45). Release 0.38.0 carries
  it.
