# Wave 58

**In progress.** Planned by the coordinator on 2026-12-01. Order 11 of
`epic:runtime-observability-depth`, its last story that does not wait on the owner's acceptance:
the control process of `deploy` writes the queue gauges of each running instance (outbox depth
and oldest age, unacknowledged envelopes per `at_least_once` binding, pending ticks per periodic
binding), carried in an optional field of the telemetry frame that an instance sends only when its
launcher asks for it.

Integration branch `wave/58`, forked from `main` after wave 57 (pull request 157). Release 0.51.0
follows this wave.

## Selection

- `story:deployed-queue-gauges` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:deployed-queue-gauges` | `crates/spindle-telemetry` (`frame.rs`, `sender.rs`, `endpoint.rs`, `lib.rs`), `crates/spindle-target/src/process.rs`, `crates/spindle-host/src/host/queues.rs`, `crates/spindle-ingress` (`observe/metrics.rs`, `lib.rs`), `crates/spindle-control` (`control.rs`, `hub.rs`, the fixture binary), `crates/spindle-cli` (`component.rs`, `cli.rs`), `ess/domains/observe.yaml`, the cases of each crate, `website/docs/concepts/observe.md`, `docs/design/observe.md`, `README.md`, `AGENTS.md`, `CHANGELOG.md` |

One unit, in its own worktree from `wave/58`.
