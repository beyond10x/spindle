---
format: aep.planning-md/3
id: story:kpi-build-figures
kind: story
status: draft
title: The Gate test build and the dependency graph do not grow unnoticed
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
- depends_on: story:kpi-test-figures
revision: 1
---
# The Gate test build and the dependency graph do not grow unnoticed

## Outcome

The Gate writes four build figures and `task check:kpi` holds them:

| figure | kind | better | value from | tolerance |
|---|---|---|---|---|
| `build.gate.test_build_ms` | sampled | lower | the `--no-run` build of `check:the_tests_pass_within_the_budget`, timed by `within.sh` (D1) | 45 % (D3) |
| `build.units` | exact | lower | packages in the resolved graph of the workspace for `x86_64-unknown-linux-gnu` (D2) | 0 |
| `build.lock.packages` | exact | lower | `[[package]]` entries of `Cargo.lock` | 0 |
| `build.lock.duplicates` | exact | lower | package names with more than one version in `Cargo.lock` | 0 |

All are lane `build`, job `gate`. The counts are read by `spindle-kpi`, not by a shell pipeline.

Lines are read at 0ee48e922 (`wave/47`).

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Measured (inventory § 2.2,
§ 2.4): the Gate test build, warm cache, 116.5 s median, 106 s min, 168 s max over 20 `main` runs,
the largest single command of the Gate, with no bound of its own; `Cargo.lock` 334 packages, 14
names with two versions (base64, bit-vec, block-buffer, const-oid, cpufeatures, crypto-common,
digest, fallible-iterator, getrandom, r-efi, sha2, syn, wasi, windows-sys).

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: all four in the Gate — inferable (inferred from `Taskfile.yml:91-96`; no ess/1
  document declares it)

## Decisions

- D1 (default A): A, the build runs as `sh scripts/within.sh 600 cargo nextest run --workspace
  --locked --no-run` with `WITHIN_RECORD` (`story:kpi-test-figures` D1); 600 s is the limit the
  build pool already puts on one job (`~/beyond10x/AGENTS.md` § A job in the pool ends within 10
  minutes), so the bound adds no new failure on the workstation. B: a record-only mode of
  `within.sh` without a bound.
- D2: `build.units` is the number of nodes of `resolve` in `cargo metadata --format-version 1
  --locked --filter-platform x86_64-unknown-linux-gnu`, written to `target/kpi/metadata.json` and
  read by `spindle-kpi measure metadata`; `cargo build --unit-graph` is unstable and not used.
- D3: the band of `build.gate.test_build_ms` follows `story:kpi-catalogue-specified` D5 over the 20
  runs of `gatebuild.tsv`: 116.5 s median, 106 s min, 168 s max gives 45 %.
- D4: a dependency bump that adds a package or a second version is a worse value, taken with
  `AUTHORIZED_BY`; one that removes one is an improvement taken in the same change.

## Acceptance

The Gate test-build time, the compile units, the lock packages and the duplicate versions are written by the Gate and held by `task check:kpi`.

- `spindle-kpi measure lock` and `measure metadata` have red and green cases in
  `crates/spindle-kpi/tests/spindle-kpi/` on small committed inputs: package count, duplicate names
  (a name with three versions counts once), a malformed file refused; each under 60 s.
- After `task check`, `target/kpi/measured/build.json` holds the four figures; on this tree
  `build.lock.packages` and `build.lock.duplicates` equal the counts `Cargo.lock` holds at the
  change (334 and 14 at 0ee48e922, unless the lock moved), and `kpi/baseline.json` holds all four.
- The Gate of the pull request compares `build.gate.test_build_ms`; its value is reported beside
  the 116.5 s median.
- With a scratch change that adds a dependency with a second version of `syn` or another duplicate,
  `task check:kpi` fails with `kpi: worse build.lock.duplicates`, shown in the report and not
  committed.
- The Gate test step stays within 120 s; the time `task check:kpi` and the two readers add to
  `task check` is reported.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `Taskfile.yml`: `check:the_tests_pass_within_the_budget` `:77-82` (the `--no-run` line `:80`), a
  task writing `target/kpi/metadata.json` — cited
- `crates/spindle-kpi/src/measure/` (lock and metadata readers) and tests — inferred
- `kpi/baseline.json` — cited; `CHANGELOG.md` — inferred
- Would collide with: `story:kpi-test-figures` (same task, `within.sh`), every lane story on
  `kpi/baseline.json` — inferred

