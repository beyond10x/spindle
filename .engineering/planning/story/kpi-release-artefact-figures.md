---
format: aep.planning-md/3
id: story:kpi-release-artefact-figures
kind: story
status: draft
title: The release workflow refuses to publish a binary, image or UI bundle that grew past its baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
revision: 1
---
# The release workflow refuses to publish a binary, image or UI bundle that grew past its baseline

## Outcome

`.github/workflows/release.yml` measures what it is about to publish and holds it against
`kpi/baseline.json` before anything is pushed, signed or uploaded:

- `artefact.release.<target>.binary_bytes`, five figures: the size of `b10x-spindle` as the
  `Package` step puts it into the archive (`release.yml:384-397`), per target of the build matrix
  (`:195-213`);
- `artefact.release.image.<platform>.bytes`, two figures: the size of the checked image the `image`
  job built and loaded (`:541-548`), `docker image inspect --format '{{.Size}}'`, per platform;
- `artefact.release.ui.dist_bytes` and `artefact.release.ui.panel_bytes`: the bytes of every file
  in `ui/dist` and `ui/dist-panel` after the `ui` job built them (`:165-174`).

All are lane `artefact`, job `release`, kind `exact`, better `lower`. Each producing job uploads a
small measurements file; a new job `kpi` needs `ui`, `build` and `image`, downloads them and runs
`spindle-kpi check --job release --against none`; `image-push`, `image-manifest`, `sign` and
`publish` need `kpi`.

Lines are read at 0ee48e922 (`wave/47`).

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Epic: "Artefact figures: the
stripped binary per target, the image per platform, the UI bundle, checked in the release workflow
before it publishes". Measured (inventory § 2.3): archives grew 21-30 kB per target from 0.37.0 to
0.38.0; the x86_64-gnu binary 45 853 616 to 45 919 024 bytes; the image 27 952 603 bytes amd64 and
26 247 391 arm64 (compressed layers); no release check limits a size today (`scripts/release-linux-binary.sh`).

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: all in the release workflow — inferable (inferred from `Taskfile.yml:91-96`; no
  ess/1 document declares it)

## Decisions

- D1 (default A): A, each size is `exact` with `percent: 1`: same toolchain and lock, same bytes, but
  every merged change moves a size a little (+0.14 % per release, 0.37.0 to 0.38.0), so a band of 1 %
  lets a release through that grew less than that, and any shrink must be taken in. This departs
  from epic D2 ("exact figures have tolerance 0"), and the report says so. B: tolerance 0, so every
  release whose binary changed fails until its sizes are taken in before the tag.
- D2: the image figure is the uncompressed size of the loaded image, known before any push; the
  compressed layer sums of the inventory are known only after the push and are not used.
- D3: the comparison with `main` does not run here (`--against none`): the tagged commit is on
  `main`, and the Gate of the change that edited the baseline held that rule.
- D4: the producing jobs write their measurements with a POSIX sh script, `scripts/kpi-size.sh
  <figure> <path>...`, which runs on the Linux and macOS runners (`wc -c`, not `stat`); only the
  `kpi` job builds `spindle-kpi`.
- D5: on a pull request that changes `release.yml` (`:13-17`) the workflow runs the same check;
  the first values are taken from that run: its first run fails `missing`, its measurement
  artifacts are taken into `kpi/baseline.json` with `task kpi:take`, and the next run passes.

## Acceptance

The `kpi` job of the release workflow holds the nine artefact sizes, and no job that pushes, signs or uploads runs before it passes.

- `scripts/release-linux-binary.adversary-test.sh` (run by
  `check:the_release_binary_checks_refuse_what_they_must`, `Taskfile.yml:60-63`) gains cases, each
  red on a stub copy and green on this tree: `publish`, `sign`, `image-push` or `image-manifest`
  without `kpi` in `needs`; a `kpi` job that does not need `build`, `image` and `ui`; a `kpi` job
  with `id-token` or `packages` permission; a build matrix target without a `binary_bytes`
  measurement. Each under 1 s.
- `scripts/kpi-size.sh` has stub cases: one file, a directory summed, a missing path refused;
  its output validates against `spindle.kpi.KpiMeasurements`.
- On the pull request, the release workflow run shows the `kpi` job comparing all nine figures and
  passing, after the take-in of D5; the report names each value beside the inventory figure where
  one exists.
- With a scratch change to the stub baseline that lowers one binary size by 2 %, the `kpi` job of a
  workflow run, or `spindle-kpi check` on the downloaded measurements locally, fails with `kpi: worse
  artefact.release.<target>.binary_bytes`; shown in the report, not committed.
- No test added here runs longer than 60 s; the Gate test step stays within 120 s.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `.github/workflows/release.yml`: `ui` `:146-187`, `build` `:189-411` (after `Package` `:384-397`),
  `image` `:490-591`, new `kpi` job, `needs` of `image-push` `:595`, `image-manifest` `:704`, `sign`
  `:808`, `publish` `:932` — cited
- `scripts/release-linux-binary.adversary-test.sh` — cited; `scripts/kpi-size.sh` (new) — inferred
- `kpi/baseline.json` — cited; `CHANGELOG.md` — inferred
- Would collide with: any change to `release.yml` and its adversary script; every lane story on
  `kpi/baseline.json` — inferred

