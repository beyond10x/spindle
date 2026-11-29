# Wave 45

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. Both stories serve vision:spindle.

Integration branch `wave/45`, forked from `wave/44` once both of wave 44's units are merged. The
scoping passes read the two unit branches of wave 44 that each story follows: `run-one-component`
at 44615f339 (`unit/w44-listeners`), `queue-families` at 9f5faec21 (`unit/w44-durations`).
Release 0.39.0 follows this wave: it changes the product.

## Selection

No test-reliability or test-budget gap is open outside wave 43. The coordinator took the next
step of each of two epics:

- `story:queue-families` (U1): step 5 of `epic:runtime-observability-depth`, after wave 44's
  `story:binding-external-timer-durations`. The epic's steps after it (`story:trace-nouns-specified`
  and the trace stories) need the operator's acceptance first. The scoping pass found that a
  served `run --observe` mostly shows the gauges at 0 and a deployed run cannot carry them; D7
  keeps the deployed run out, so the story ships the source of the gauges and says where they
  show.
- `story:run-one-component` (U2): the next step of `epic:split-run`. `story:deploy-launches-any-model`
  and `story:component-process-observe` wait on it. It takes the launcher contract `deploy` gives
  `play --component` since wave 44, inherited listeners included (D4).

Left out:

- `story:telemetry-frame-capacity`: its design is open (wave 41).
- `story:telemetry-binding-per-vm-instance`: `deploy` launches no VM target yet.
- `story:deploy-launches-any-model`, `story:component-process-observe`: they depend on U2.
- `story:egress-tests-steady-under-load`: stale (wave 44).

Each story was scoped by one scoping pass. Its `## Scope` holds its surface.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:queue-families` | `crates/spindle-channel/src/{endpoint,outbox}.rs` and its tests, `crates/spindle-timer/src/lib.rs`, `crates/spindle-host/src/host.rs`, `crates/spindle-host/src/host/reader.rs`, `crates/spindle-ingress/src/observe/metrics.rs`, `crates/spindle-ingress/src/observe.rs`, `ess/domains/observe.yaml` and its projections, `ess/fixtures/observe/metrics/families.json`, the observe docs, `CHANGELOG.md` `### Added` |
| U2 | `story:run-one-component` | `crates/spindle-cli/src/{component,cli,main}.rs`, `crates/spindle-cli/tests/spindle-cli`, `website/docs/reference/cli.md` (generated), `website/docs/concepts/environment-and-admission.md`, `website/docs/examples/rally.md`, `CHANGELOG.md` `### Added` |

The two units run side by side. They share only `CHANGELOG.md` (both under `### Added`) and,
possibly, `AGENTS.md`'s map. U1 merges first.
