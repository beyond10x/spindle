# Wave 52

**In progress.** Planned by the coordinator on 2026-11-30. Two lane stories of `epic:kpi-ratchet`
that depend on `story:kpi-test-figures` (wave 51): U1 holds the Gate's test-build time and the
dependency graph of `Cargo.lock`; U2 holds the time of the docs build and of the generated-page
check in Build documentation. Both are re-read at 8b0a42925 (`wave/51` closed, with `main` after
wave 50 merged in).

Integration branch `wave/52`, forked from `wave/51` at 8b0a42925; `main` is merged in once wave 51
lands. Release 0.46.0 follows this wave.

## Selection

- `story:kpi-build-figures` (U1)
- `story:kpi-docs-figures` (U2)

Left out: `story:kpi-ci-job-figures` depends on both and forms wave 53.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:kpi-build-figures` | `Taskfile.yml` (the `--no-run` line of `check:the_tests_pass_within_the_budget` with its own `WITHIN_RECORD`, `check:within_fails_over_its_bound`, a new `kpi:measure:build` in `check`), `crates/spindle-kpi` (`measure lock`, its samples and cases), `kpi/baseline/build.json` (new), `ess/kpi/build.json` (the band), line 59 of `scripts/kpi-catalogue.adversary-test.sh`, `kpi/baseline/test.json` (the test count), `CHANGELOG.md` |
| U2 | `story:kpi-docs-figures` | `.github/workflows/pages.yml` (Build documentation: `WITHIN_RECORD` on the page check, the docs build under `within.sh 180` and `timeout-minutes: 4`, two `record` steps and a `check` step), one case in the `pages.yml` section of `scripts/gate-scripts.adversary-test.sh`, `kpi/baseline/docs.json` (new), `ess/kpi/docs.json` (the bands), lines 74-75 of `scripts/kpi-catalogue.adversary-test.sh`, `CHANGELOG.md` |

The two units run side by side. Shared files:

- `scripts/kpi-catalogue.adversary-test.sh`: U1 edits line 59, U2 lines 74-75; the hunks are 14
  lines apart and merge without a conflict. The merge runs `check:kpi-catalogue-adversary` after
  both.
- `CHANGELOG.md`: each unit adds one line under Added.
- `kpi/baseline/test.json`: U1 adds tests and takes the count; U2 adds a case to a shell script,
  not a Rust test. The coordinator takes the count again after the merges.

Merge order: U1, U2.
