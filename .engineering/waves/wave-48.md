# Wave 48

**In progress.** Planned by the coordinator on 2026-11-29. Two stories finish `epic:split-run`'s
promise that `run --component` runs one component of any specification, and that `deploy` runs a
placement of a specification other than rally; the third is the ratchet check of
`epic:kpi-ratchet`, which every figure story of that epic reads.

Integration branch `wave/48`, forked from `wave/47` after its close (a6657c3fa). Release 0.42.0
follows this wave.

## Selection

- `story:run-component-answers-external-causes` (U1)
- `story:deploy-launches-any-model` (U2), which depends on U1
- `story:kpi-ratchet-check` (U3)

Left out: the figure stories of `epic:kpi-ratchet` (runtime, test, build, release artefact, docs and
CI job), which read U3's check; they follow in the next waves.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:run-component-answers-external-causes` | `crates/spindle-cli/src/{cli,main,component}.rs` (the `run` help and `RunComponent`), `crates/spindle-host/src/host/component.rs`, `crates/spindle-cli/tests/spindle-cli/{split_causes,run_component,main}.rs`, `crates/spindle-cli/tests/fixtures/split-http-cause`, `website/docs/concepts/environment-and-admission.md`, `website/docs/reference/cli.md`, `AGENTS.md` (the `spindle-cli` row), `CHANGELOG.md` |
| U2 | `story:deploy-launches-any-model` | `crates/spindle-cli/src/deploy.rs`, `crates/spindle-cli/src/cli.rs` (the `Deploy` help), `crates/spindle-cli/tests/spindle-cli/deploy.rs`, `examples/placements/rally-processes.toml`, `docs/design/observe.md`, `website/docs/reference/cli.md` (regenerated), `CHANGELOG.md` |
| U3 | `story:kpi-ratchet-check` | `crates/spindle-kpi/` (new), `Cargo.lock`, `Taskfile.yml` (`check`, `check:kpi`, `kpi:take`, `kpi:seed`), `.github/workflows/ci.yml`, `AGENTS.md` (a new `crates/spindle-kpi/` row after the `crates/spindle-kpi-api/` row), `CHANGELOG.md` |

The three units run side by side. U1 and U2 share `crates/spindle-cli/src/cli.rs` in different
help texts and the generated `website/docs/reference/cli.md`, which U2 regenerates after U1 is
merged; U1 and U3 share `AGENTS.md` in different rows; all three add one `CHANGELOG.md` entry. U1
merges first, then U2, then U3.
