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
scope:
- confidence: cited
  path: .github/workflows/release.yml
- confidence: cited
  path: kpi/baseline/artefact.json
- confidence: cited
  path: scripts/release-linux-binary.adversary-test.sh
revision: 6
---
# The release workflow refuses to publish a binary, image or UI bundle that grew past its baseline

## Outcome

`.github/workflows/release.yml` measures what it is about to publish and holds it against
`kpi/baseline/artefact.json` before anything is pushed, signed or uploaded:

- `artefact.release.<target>.published_binary_bytes`, five figures: the size of `b10x-spindle` as
  the `Package` step puts it into the archive (`release.yml:384-397`), per target of the build
  matrix (`:195-213`). The release does not strip it (`grep -n -i strip release.yml Cargo.toml`
  has no match), so the figure is the unstripped binary as published, and its name says so (D7).
- `artefact.release.image.<platform>.bytes`, two figures: the size of the checked image the `image`
  job built and loaded (`:541-548`), `docker image inspect --format '{{.Size}}'`, per platform;
- `artefact.release.ui.dist_bytes` and `artefact.release.ui.panel_bytes`: the bytes of every file
  in `ui/dist` and `ui/dist-panel` after the `ui` job built them (`:165-174`).

All are lane `artefact`, kind `exact`, better `lower`, declared by `story:kpi-catalogue-specified`
(variants of `spindle.kpi_artefact.Figure`, entries of `ess/kpi/artefact.json` with `percent: 1`,
D2 option B; the image ids are `artefact.release.image.linux-amd64.bytes` and
`artefact.release.image.linux-arm64.bytes`, after the matrix `platform` `:502-505`). This story
records them and adds their values in `kpi/baseline/artefact.json`. The binary and UI figures are
job `release`, the image figures job `release-image`.

A new job `kpi` needs `ui`, `build` and `image`, runs when `ui` and `build` succeeded and `image`
succeeded or was skipped (D6), downloads the archives and the UI bundles, records each size with
`spindle-kpi record --bytes-of`, records the image sizes the `image` job wrote with `--from-file`,
and runs `spindle-kpi check --job release --lane artefact --against none`, and `--job release-image`
as well when `image` ran. `image-push`, `image-manifest`, `sign` and `publish` need `kpi` and
require its success. Nothing that is shipped changes.

Lines are read at fca2e6444 (`wave/47`); outside the planning store the tree equals 0ee48e922.

## Why

The owner, 2026-11-29: "not only runtime, also CI, build-time, etc". Epic: "Artefact figures: the
binary per target, the image per platform, the UI bundle, checked in the release workflow before it
publishes". Measured (inventory § 2.3): archives grew 21-30 kB per target from 0.37.0 to 0.38.0; the
x86_64-gnu binary 45 853 616 to 45 919 024 bytes; the image 27 952 603 bytes amd64 and 26 247 391
arm64 (compressed layers); no release check limits a size today (`scripts/release-linux-binary.sh`).
After plan critics round 1 the Gate builds no release binary (`story:kpi-gate-binary-figure`,
withdrawn): this workflow holds every artefact size, and a release follows each wave.

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: all in the release workflow, the image figures in the check that runs when the
  `image` job ran — inferable (inferred from `Taskfile.yml:91-96`; no ess/1 document declares it)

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
- D4 (replaces `scripts/kpi-size.sh` of revision 1, round 1 decision 3): no shell script writes a
  measurement. The `kpi` job is the only one that builds `spindle-kpi`; it measures the archives and
  UI bundles it downloads (`build` uploads each archive, `:403-410`; `ui` uploads `ui-dist` and
  `ui-panel`, `:175-187`). The `image` job writes one integer, the image size, into a file beside
  its checked image id in the `image-checked-<target>` artifact (`:578-585`), which the `kpi` job
  records with `--from-file`.
- D5: on a pull request that changes `release.yml` (`:13-17`) the workflow runs the same check.
  The values are exact and come from this story's own pull request: its first run fails `missing`,
  the measurements of that run are taken into `kpi/baseline/artefact.json` with `task kpi:take`, and
  the next run passes. No `main` run is waited for.
- D6 (plan critics round 1, acceptance note): the `image` job is skipped on a commit without a
  Containerfile (`:492`), and `sign` and `publish` admit that case (`:807`, `:931`). The `kpi` job
  admits `image` skipped, so such a backfill still publishes; the image figures are checked only
  when `image` ran, which is why they are a job of their own (`release-image`).
- D7 (plan critics round 1, scope): the epic's revision 1 said "the stripped binary per target";
  the binary shipped is not stripped, and this story changes nothing that ships, so the figure is
  the published binary and is named `published_binary_bytes`. The epic's Outcome is amended to
  match.
- D8: a backfill of a tag older than this story has no artefact lane; its `kpi` job holds nothing
  and passes.
- D9 (coordinator's decision after round 1, catalogue D2 option B): the nine ids and their
  catalogue entries (with D1 A's `percent: 1`) are declared by `story:kpi-catalogue-specified`; this
  story touches no ESS source, no catalogue and no generated output. If D1 B is chosen, this story
  sets the nine tolerances to 0 in `ess/kpi/artefact.json`. A figure id it finds it needs beyond
  those nine (a new matrix target) is added to `ess/domains/kpi-artefact.yaml` and
  `ess/kpi/artefact.json` with a regeneration, and the report states it as a departure.

## Acceptance

The `kpi` job of the release workflow holds the nine artefact sizes, runs when the image job was skipped, and no job that pushes, signs or uploads runs before it passes.

- `scripts/release-linux-binary.adversary-test.sh` (run by
  `check:the_release_binary_checks_refuse_what_they_must`, `Taskfile.yml:60-63`) gains cases, each
  red on a stub copy and green on this tree: `publish`, `sign`, `image-push` or `image-manifest`
  without `kpi` in `needs` or without its success in `if:`; a `kpi` job that does not need `build`,
  `image` and `ui`; a `kpi` job whose `if:` does not admit a skipped `image`; a `kpi` job with
  `id-token` or `packages` permission; a build matrix target without a `published_binary_bytes`
  record; an `image` job that uploads no size. Each under 1 s.
- `kpi/baseline/artefact.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_artefact.Figure`; `spindle-kpi check` holds the lane (no "not held" line for
  `artefact`).
- On the pull request, the release workflow run shows the `kpi` job comparing all nine figures and
  passing, after the take-in of D5; the report names each value beside the inventory figure where
  one exists.
- With a scratch change to the baseline that lowers one binary size by 2 %, `spindle-kpi check` on
  the downloaded measurements fails with `kpi: worse
  artefact.release.<target>.published_binary_bytes`; shown in the report, not committed.
- No test added here runs longer than 60 s; the Gate test step stays within 120 s.

## Scope

Lines read at fca2e6444. Every line is **cited** or **inferred**.

- `.github/workflows/release.yml`: `ui` `:146-187`, `build` `:189-411` (archives uploaded
  `:403-410`), `image` `:490-591` (size file beside `:578-585`), new `kpi` job, `needs` and `if:` of
  `image-push` `:594-595`, `image-manifest` `:703-704`, `sign` `:807-808`, `publish` `:931-932` —
  cited
- `scripts/release-linux-binary.adversary-test.sh` — cited
- `kpi/baseline/artefact.json` (new) — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched: `crates/spindle-kpi/` (it records with `--bytes-of` and `--from-file` of
  `story:kpi-ratchet-check`); `ess/` and the generated projections (D9) — inferred
- Would collide with: any change to `release.yml` and its adversary script — inferred
