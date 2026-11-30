# Wave 53

**In progress.** Planned by the coordinator on 2026-11-30. The last lane story of `epic:kpi-ratchet`:
the Gate, macOS and Build documentation jobs each hold their own wall time against
`kpi/baseline/ci.json`. It depends on the build and docs lanes of wave 52 and is re-read at
a981cd904 (`wave/52` closed).

Integration branch `wave/53`, forked from `wave/52` at a981cd904; `main` is merged in once wave 52
lands. Release 0.47.0 follows this wave.

## Selection

- `story:kpi-ci-job-figures` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:kpi-ci-job-figures` | `.github/workflows/ci.yml` (a start step before the checkout and a wall step in Gate and macOS, `id: cache` on rust-cache), `.github/workflows/pages.yml` (the same in Build documentation, the wall step before Upload), `kpi/baseline/ci.json` (new), `ess/kpi/ci.json` (bands and the docs `measured_by`), lines 62-64 of `scripts/kpi-catalogue.adversary-test.sh`, cases in `scripts/gate-scripts.adversary-test.sh`, `CHANGELOG.md` |

One unit; nothing runs beside it. The seed of the Gate and docs figures needs re-runs of the pull
request's own jobs, so the unit's figures are taken on its pull request before the wave closes.
