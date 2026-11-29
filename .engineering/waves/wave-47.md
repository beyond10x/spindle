# Wave 47

**In progress.** Planned by the coordinator on 2026-11-29 on the owner's order that day: "make sure
we have kpis on our spec where it makes sense ... Then make sure we never go below it - not only
runtime, also CI, build-time, etc". All three stories decompose `epic:kpi-ratchet` and serve
vision:spindle.

Integration branch `wave/47`, forked from `wave/46` after its close (0ee48e922). Release 0.41.0
follows this wave.

## Selection

The epic's measurement found two budget defects, and the repository's rules put a budget defect
before the next feature: the macOS lanes run with no per-test or step bound, and the Build
documentation job's generated-page check compiles uncached (499 s in the last run). The third
story declares every figure in the specification, which every later story of the epic reads.

- `story:macos-lanes-within-budget` (U1)
- `story:docs-page-check-cached` (U2)
- `story:kpi-catalogue-specified` (U3)

Left out: the rest of `epic:kpi-ratchet` (the ratchet check, then the runtime, test, build,
release-artefact, docs and CI-job figures), which depends on U1 and U3; and
`story:run-component-answers-external-causes` and `story:deploy-launches-any-model`, scoped for
this wave before the owner's order and moved behind the epic.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:macos-lanes-within-budget` | `.github/workflows/ci.yml` (the macOS job), `.config/nextest.toml`, `Taskfile.yml` (one task after `check:postgres:run`), `scripts/gate-scripts.adversary-test.sh` (the nextest pin check and a section of its own), `CHANGELOG.md` |
| U2 | `story:docs-page-check-cached` | `.github/workflows/pages.yml`, `scripts/gate-scripts.adversary-test.sh` (a section of its own before the summary), `CHANGELOG.md` |
| U3 | `story:kpi-catalogue-specified` | `ess/domains/kpi.yaml` and six `ess/domains/kpi-<lane>.yaml`, `ess/system.yaml`, `ess/ess-inputs.yaml`, `ess/kpi/`, `ess/fixtures/kpi`, the generated outputs (`ess/generated/jsonschema`, `crates/spindle-kpi-api`, `crates/spindle-observe-api`, `ui/src/api/generated`), `Taskfile.yml` (the roots and the fixture loop), `Cargo.toml`, `docs/design/spindle.md`, `CHANGELOG.md` |

The three units run side by side. U1 and U2 share `scripts/gate-scripts.adversary-test.sh`, each in
a section of its own; U1 and U3 share `Taskfile.yml` in different tasks; all three add one
`CHANGELOG.md` entry. U1 merges first, then U2, then U3.
