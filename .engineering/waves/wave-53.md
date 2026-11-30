# Wave 53

**In progress.** Planned by the coordinator on 2026-11-30. The last lane story of `epic:kpi-ratchet`
(U1): the Gate, macOS and Build documentation jobs each hold their own wall time against
`kpi/baseline/ci.json`. U2 is a defect of the same epic, taken before the next feature wave: a
sampled figure's band must hold the runner spread its own seed shows, so that a Gate does not fail
on a slow runner.

Integration branch `wave/53`, forked from `wave/52` at a981cd904, with `main` after wave 52 merged
in (18336e24e). Release 0.47.0 follows this wave.

## Selection

- `story:kpi-ci-job-figures` (U1)
- `story:kpi-sampled-band-holds-runner-spread` (U2, depends on U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:kpi-ci-job-figures` | `.github/workflows/ci.yml` (a start step before the checkout and a wall step in Gate and macOS, `id: cache` on rust-cache), `.github/workflows/pages.yml` (the same in Build documentation, the wall step before Upload), `kpi/baseline/ci.json` (new), `ess/kpi/ci.json` (bands and the docs `measured_by`), lines 62-64 of `scripts/kpi-catalogue.adversary-test.sh`, cases in `scripts/gate-scripts.adversary-test.sh`, `scripts/kpi-ci-span.sh`, `CHANGELOG.md` |
| U2 | `story:kpi-sampled-band-holds-runner-spread` | `crates/spindle-kpi` (`seed`'s band rule, a new `reband`, their cases), `Taskfile.yml` (`kpi:seed`, `kpi:reband`), `ess/domains/kpi.yaml` (the `Spread` summary) and its generated files, the tolerance of every sampled entry in `ess/kpi/*.json`, `kpi/baseline/*.json`, the percent column of the catalogue table, `AGENTS.md:43`, `CHANGELOG.md` |

U2 starts after U1 is merged into `wave/53`; they share `ess/kpi/ci.json`, `kpi/baseline/ci.json`,
rows 62-64 of the catalogue table, `CHANGELOG.md` and `AGENTS.md`. U1 hands the re-seed of the Gate
and docs wall figures to U2. The docs wall figure is seeded from 20 attempts of pull request 149's
Build documentation job; nothing is pushed to `wave/53` until they are recorded.
