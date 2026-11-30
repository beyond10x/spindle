# Wave 50

**In progress.** Planned by the coordinator on 2026-11-30. U1 closes the deployment generator's
event delivery and state directory, promised to cloudspec for 0.44.0. U2 fixes a defect the
adversary of wave 49 found, where spindle answered differently from ESS's interpreter. U3 and U4
are the first two lane stories of `epic:kpi-ratchet`: the runtime figures, and the release
artefact figures checked before the release workflow publishes. All four are checked against the
code at 49631a56b (`wave/49` closed).

Integration branch `wave/50`, forked from `main` after release 0.43.0 (bd2812367). Release 0.44.0
follows this wave.

## Selection

- `story:run-reads-cloudspec-events-environment` (U1)
- `story:an-update-that-writes-the-identity-moves-the-row` (U2)
- `story:kpi-runtime-figures` (U3)
- `story:kpi-release-artefact-figures` (U4)

Left out and withdrawn: `story:decimal-text-in-dead-letters-and-replay`. No route shows a dead
letter's input, and a replay reads every `Decimal` input as the number its text parses to. That
leaves the draft no outcome to deliver (`crates/spindle-ingress/src/console.rs:686-723`,
`crates/spindle-kernel/src/execute.rs:299-311`).

The other four KPI lane stories (`story:kpi-test-figures`, `story:kpi-build-figures`,
`story:kpi-docs-figures`, `story:kpi-ci-job-figures`) carry their reviewed bodies and stay draft
for the next wave, in their `depends_on` order: test, then build and docs, then ci-job.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:run-reads-cloudspec-events-environment` | `crates/spindle-cli/src/{cloudspec,egress,main,cli,serve}.rs`, one helper in `crates/spindle-capability/src/environment.rs`, `Taskfile.yml` (three `env -u` lines), `scripts/gate-scripts.adversary-test.sh:275`, a new cli test module `cloudspec_events.rs`, `deployment-targets.md`, `environment-and-admission.md` (the `[egress]` section), `status.rs:503-508`, `CHANGELOG.md` |
| U2 | `story:an-update-that-writes-the-identity-moves-the-row` | `crates/spindle-kernel/src/execute.rs` (the supplied-instance branch), the adversary's re-key fixture and cases from 1a38cf2f7, a new kernel test module `re_key.rs`, one case in the kernel's `postgres.rs`, `specification.md`, one new row in `status.rs` near `:257-263`, `CHANGELOG.md` |
| U3 | `story:kpi-runtime-figures` | `crates/spindle-host/tests/spindle-host/{main,figures}.rs`, the dev-dependencies of `crates/spindle-host/Cargo.toml` and `crates/spindle-kernel/Cargo.toml`, `Cargo.lock`, `crates/spindle-kernel/src/sqlite.rs:3403-3421`, `kpi/baseline/runtime.json` (new), `CHANGELOG.md` |
| U4 | `story:kpi-release-artefact-figures` | `.github/workflows/release.yml` (the `pull_request` paths, a size step in `image`, a new `kpi` job, the `needs` of `image-push`, `image-manifest`, `sign` and `publish`, a `baseline_from_main` dispatch input), `scripts/release-linux-binary.adversary-test.sh`, `kpi/baseline/artefact.json` (new), `AGENTS.md` § Cutting a release, `CHANGELOG.md` |

The four units run side by side. Shared files:

- `CHANGELOG.md`: every unit adds an entry (U1, U3 and U4 under Added, U2 under Fixed).
- `crates/spindle-docs/src/status.rs` (rows about 240 lines apart) and the generated
  `website/docs/status.md` and `website/data/status.json`: U1 and U2. U1 also regenerates
  `website/docs/reference/cli.md`, which no other unit touches.
- `kpi/baseline/test.json`: U3 edits it only if `story:kpi-test-figures` has landed, which it has
  not in this wave, so no unit touches it.
- `Cargo.lock`: U3 only. If U1 adds a dependency, the later merge takes the lock again.
- U4's figures measure the binaries U1 changes; the release pull request of 0.44.0 takes the
  artefact sizes in (U4's D10).

Merge order: U1, U2, U3, U4. U2 depends on U1 for merge order only. Each unit regenerates the
pages on its own branch (`task docs-generate`) and passes `task docs-check` there. The
coordinator resolves the CHANGELOG and the generated pages at each merge, regenerates the pages on
`wave/50` after the last merge, and runs `task docs-check` there.
