# Wave 46

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. Both stories serve vision:spindle.

Integration branch `wave/46`, forked from `wave/45` after its close (39003328e), which holds wave
44 and release 0.37.0. Both scoping passes read `wave/45` at aeab6df53, with both of wave 45's
units merged. Release 0.40.0 follows this wave: it changes the product.

## Selection

No test-reliability or test-budget gap is open: wave 44 took the day's third VM failure
(`story:qemu-exit-report-interleaved`). The coordinator took the next step of each of two epics:

- `story:periodic-bindings-in-run` (U1): the next step of `epic:split-run` after wave 45's
  `story:run-one-component`, and the first gap of `story:deploy-launches-any-model`, which depends
  on it: moving `deploy` from `play --component` to `run --component` would otherwise stop every
  periodic binding of a deployed run.
- `story:console-pages-specified` (U2): the first story of `epic:observability-console`; it
  depends on nothing, and `story:trace-nouns-specified` and `story:console-server` wait on it.

Left out:

- `story:run-component-answers-external-causes`: it lands on `crates/spindle-cli/src/component.rs`
  beside U1; it follows in wave 47, then `story:deploy-launches-any-model`.
- `story:deployed-queue-gauges`: its frame design is open, as `story:telemetry-frame-capacity`'s
  is (wave 41), and it would change again once `deploy` runs `run --component`.
- `story:control-launches-microvms`: it lands on the two VM launcher crates wave 44 just changed
  and costs VM-lane tests; a later wave.
- `story:component-process-observe`: it depends on `story:deploy-launches-any-model`'s process
  layout.

Each story was scoped by one scoping pass. Its `## Scope` holds its surface.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:periodic-bindings-in-run` | `crates/spindle-cli/src/{component,serve,cli,main}.rs`, `crates/spindle-cli/src/ticks.rs` (new), `crates/spindle-cli/tests/spindle-cli`, `website/docs/reference/cli.md` (generated), `website/docs/examples/rally.md`, `website/docs/concepts/environment-and-admission.md`, `CHANGELOG.md` `### Added` |
| U2 | `story:console-pages-specified` | `ess/domains/observe.yaml` and its projections (`ess/generated/jsonschema`, `crates/spindle-observe-api`, `ui/src/api/generated`), `ess/fixtures/observe/console/` (new), `Taskfile.yml`, `crates/spindle-cli/tests/spindle-cli/console_pages.rs` (new), `docs/design/observe.md`, `CHANGELOG.md` `### Added` |

The two units run side by side. They share `crates/spindle-cli/tests/spindle-cli/main.rs` (one
`mod` line each), `CHANGELOG.md` (both under `### Added`) and, possibly, `AGENTS.md`'s map. U1
merges first.
