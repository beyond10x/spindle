---
format: aep.planning-md/3
id: story:kpi-release-artefact-figures
kind: story
status: implemented
title: The release workflow refuses to publish a binary, image or UI bundle that grew past its baseline
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
scope:
- confidence: cited
  path: .github/workflows/release.yml
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: kpi/baseline/artefact.json
- confidence: cited
  path: scripts/release-linux-binary.adversary-test.sh
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T04:18:39Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-30T04:18:39Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-30T08:23:36Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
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

The `image` job writes its image size, one integer, into an artifact `image-size-<target>` on every
event, a pull request included (D4). A new job `kpi` needs `ui`, `build` and `image`, runs when `ui`
and `build` succeeded and `image` succeeded or was skipped (D6), checks out the commit the workflow
builds with its tags, downloads the archives, the UI bundles and the image sizes, records each size
with `spindle-kpi record --bytes-of` or `--from-file`, and runs `spindle-kpi check --job release
--lane artefact --against <previous release tag>` (D3), and `--job release-image` as well when
`image` ran. It uploads `target/kpi/measured/` as an artifact `kpi-measured` on every event (D5).
`image-push`, `image-manifest`, `sign` and `publish` need `kpi` and require its success. Nothing that
is shipped changes.

The workflow also runs on a pull request that changes `Cargo.toml` or `kpi/baseline/artefact.json`,
so the release pull request, which sets the workspace version in `Cargo.toml` (AGENTS.md § Cutting
a release, step 1), measures the sizes the tag will publish and takes them into the baseline before
the tag exists (D10).

Lines are re-read at 49631a56b (`wave/49` closed), where `story:kpi-catalogue-specified`, `story:kpi-ratchet-check`, `story:macos-lanes-within-budget` and `story:docs-page-check-cached` are implemented.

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
  from epic D2's tolerance 0 for exact figures; epic D2 names it as its one exception. B: tolerance
  0, so every release whose binary changed fails until its sizes are taken in before the tag.
- D2: the image figure is the uncompressed size of the loaded image, known before any push; the
  compressed layer sums of the inventory are known only after the push and are not used.
- D3 (replaces `--against none`, plan critics round 2, scope): the Gate holds only the lanes it
  measures, so no other step holds `baseline-worse-without-decision` for
  `kpi/baseline/artefact.json`. The `kpi` job compares against the previous release tag, `git
  describe --tags --abbrev=0 --match '[0-9]*.[0-9]*.[0-9]*' HEAD^`: on a tag run the release before
  this one, on a backfill the release before the backfilled tag, on a pull request the last release
  on its base branch. Its checkout has `fetch-depth: 0` and `fetch-tags: true`, as the `provenance`
  job's (`:53-58`). A tag without `kpi/baseline/artefact.json` (every release before this story)
  skips the rule with the printed line (`story:kpi-ratchet-check` D2), and the job log names the tag
  either way.
- D4 (replaces `scripts/kpi-size.sh` of revision 1, round 1 decision 3; round 2, acceptance): no
  shell script writes a measurement. The `kpi` job is the only one that builds `spindle-kpi`. It
  downloads the archives (`build` uploads each `.tar.gz`, `:403-410`) and the UI bundles (`ui`
  uploads `ui-dist` and `ui-panel`, `:175-187`). From each archive it extracts the one member
  `b10x-spindle-<version>-<target>/b10x-spindle` (the name the `Package` step checks, `:398`) and
  runs `--bytes-of` on that file, never on the `.tar.gz`; the UI figures are `--bytes-of` on the
  two downloaded directories. The `image` job runs on a pull request too
  (`:492`), but records and uploads its checked image id only on other events (`:573-585`); so its
  size goes into a step and an artifact of their own, `image-size-<target>`, with no event
  condition, and the `kpi` job records it with `--from-file`. On a pull request the image figures
  are recorded and compared like the others.
- D5 (round 2, design): on a pull request that changes `release.yml` (`:13-17`) the workflow runs
  the same check. The values are exact and come from this story's own pull request: its first run
  has no `kpi/baseline/artefact.json`, so the lane is printed "not held" and the job passes; the
  `kpi` job uploads its `target/kpi/measured/` as the artifact `kpi-measured` on every event; the
  implementor downloads it (`gh run download <run> -n kpi-measured`) and runs `task kpi:take
  LANES=artefact MEASURED=<dir> COMMIT=<the run's merge commit>` (`story:kpi-ratchet-check` D9;
  `kpi:take` defaults to `runtime,test,build`, `Taskfile.yml:516`, so `LANES=artefact` is
  required), which creates the baseline file; the next run holds the lane and passes. No `main` run is waited for.
- D6 (plan critics round 1, acceptance note): the `image` job is skipped on a commit without a
  Containerfile (`:492`), and `sign` and `publish` admit that case (`:807`, `:931`). The `kpi` job
  admits `image` skipped, so such a backfill still publishes; the image figures are checked only
  when `image` ran, which is why they are a job of their own (`release-image`).
- D7 (plan critics round 1, scope): the epic's revision 1 said "the stripped binary per target";
  the binary shipped is not stripped, and this story changes nothing that ships, so the figure is
  the published binary and is named `published_binary_bytes`. The epic's Outcome is amended to
  match.
- D8 (round 3): the `kpi` job checks out the commit the workflow builds (on a backfill the tag,
  `release.yml:58`). Its first step after the checkout tests for `crates/spindle-kpi/Cargo.toml`.
  When the crate is missing, as on every tag before this story, it prints one line,
  `kpi: <tag> has no artefact lane (crates/spindle-kpi/Cargo.toml); nothing held`, into the log and
  `$GITHUB_STEP_SUMMARY`, skips the build of `spindle-kpi` and every record and check step, and
  passes, so `sign` and `publish` of such a backfill still run. When the crate is present and the
  baseline file it holds against (D11) is missing, as on this story's own first pull-request run,
  the job builds `spindle-kpi`, records all nine figures, uploads `kpi-measured`, and the check
  prints the lane "not held" (`crates/spindle-kpi/src/rules.rs:214-217`) and passes (D5).
- D11 (round 3, what a tag run red on `kpi` does): the tag stays where it is; tags are immutable
  and are not moved. `image-push`, `image-manifest`, `sign` and `publish` need `kpi`, so nothing of
  that tag is pushed, signed or uploaded. The values are taken into `kpi/baseline/artefact.json` on
  `main` by a pull request: the next release pull request, or one of its own, with the take-in of
  D10. The release is then published by a rerun of the workflow for that tag, the backfill
  (`workflow_dispatch` with `tag`, which runs from `refs/heads/main`, `:43-50`) with a new boolean
  input `baseline_from_main`, default `false`. Only with `baseline_from_main: true` does the `kpi`
  job read `kpi/baseline/artefact.json` from the dispatching commit (`github.sha`, `main`) over the
  tag's copy (`git show "$GITHUB_SHA:kpi/baseline/artefact.json"`); a backfill without it, and every
  tag push and pull request, reads the checked-out file, so a backfill of an earlier tag holds its
  sizes against its own baseline. Either way it compares against the release before the tag (D3),
  and the D8 guard tests the checked-out tag's own tree for `crates/spindle-kpi/Cargo.toml`.
- D9 (coordinator's decision after round 1, catalogue D2 option B): the nine ids and their
  catalogue entries (with D1 A's `percent: 1`) are declared by `story:kpi-catalogue-specified`; this
  story touches no ESS source, no catalogue and no generated output. If D1 B is chosen, this story
  sets the nine tolerances to 0 in `ess/kpi/artefact.json` and, in the same change, lines 63-71 of
  the table in `scripts/kpi-catalogue.adversary-test.sh` from `p1` to `0`, since
  `check:kpi-catalogue-adversary` in `task check` compares the catalogue with that table (line
  102); those nine lines sit beside the hunks of `story:kpi-ci-job-figures` (60-62) and
  `story:kpi-docs-figures` (72-73), so under B this story takes them after both have merged and
  merges main before it edits the table. A figure id it finds it needs beyond
  those nine (a new matrix target) is added to `ess/domains/kpi-artefact.yaml` and
  `ess/kpi/artefact.json` with a regeneration, and to the table of
  `scripts/kpi-catalogue.adversary-test.sh`, whose count check (`[ "$n" -eq 35 ]`, line 89) and
  per-lane enum comparison (lines 95-99) move with it; the report states it as a departure.
- D10 (round 3): an exact figure below its baseline is `improved-not-taken` at any distance
  (`crates/spindle-kpi/src/rules.rs:287`, `(!sampled && by < 0)`), and an exact one more than 1 %
  above it is `worse` (`:279`). With the workflow running on a pull request only for `release.yml`,
  `scripts/release-linux-binary.sh` and `Containerfile` (`release.yml:13-17`), most releases would
  first measure their sizes in the tag run, where any shrink or a growth over 1 % fails `kpi` after
  the tag is pushed, and tags are immutable. So the `pull_request` paths gain `Cargo.toml` and
  `kpi/baseline/artefact.json`. The release pull request always changes `Cargo.toml`, so its run
  measures the sizes. When `kpi` fails there, the release pull request takes them in: download
  `kpi-measured`, run `task kpi:take LANES=artefact MEASURED=<dir> COMMIT=<the run's merge commit>`,
  with `AUTHORIZED_BY=<decision id>` for a worse value, and commit. The tag run is expected to
  measure the same bytes: it builds the same tree (the ruleset keeps the branch up to date, so the
  merge commit holds the tree the pull request's run measured), with `--locked` dependencies
  (`release.yml:318`) and the toolchain `rust-toolchain.toml` pins (`1.98.1`). The build step sets
  no `SOURCE_DATE_EPOCH` (`:306-330`; `:446` is the SBOM step and `:544` the image build), so this
  is not proven ahead: the first tag run after this story is the proof, and its report names
  `artefact.release.x86_64-unknown-linux-gnu.published_binary_bytes` of the pull request's run and
  of the tag run side by side. `image-push` refuses an image whose ID differs from the checked one.
  The take-in goes into AGENTS.md § Cutting a release inside step 3, between opening the release
  pull request and merging it: the release pull request is not merged before its release workflow
  run is green on the head that carries the take-in commit (when one was needed). A pull request
  that changes a workspace `Cargo.toml` dependency also runs the workflow, which is the cost of
  this trigger.

## Acceptance

The `kpi` job of the release workflow holds the nine artefact sizes, runs when the image job was skipped, and no job that pushes, signs or uploads runs before it passes.

- `scripts/release-linux-binary.adversary-test.sh` (run by
  `check:the_release_binary_checks_refuse_what_they_must`, `Taskfile.yml:65-68`) gains cases, each
  red on a stub copy and green on this tree: `publish`, `sign`, `image-push` or `image-manifest`
  without `kpi` in `needs` or without its success in `if:`; a `kpi` job that does not need `build`,
  `image` and `ui`; a `kpi` job whose `if:` does not admit a skipped `image`; a `kpi` job with
  `id-token` or `packages` permission; a build matrix target without a `published_binary_bytes`
  record; an `image` job whose size step or `image-size-<target>` upload runs only off a pull
  request, or that uploads no size; a `kpi` job with `--against none`, or whose checkout fetches no
  tags; a `kpi` job that does not upload `kpi-measured`; `pull_request` paths without `Cargo.toml`
  or without `kpi/baseline/artefact.json`; a `kpi` job whose `--bytes-of` names a `.tar.gz` (D4);
  a `kpi` job with no step that tests for `crates/spindle-kpi/Cargo.toml` before it builds
  `spindle-kpi` (D8); a `kpi` job that skips its record and upload steps when only the baseline
  file is missing (D8); a `kpi` job that on `workflow_dispatch` with `baseline_from_main: true`
  does not read the baseline from `$GITHUB_SHA`, or that reads it from `$GITHUB_SHA` without that
  input (D11). Each under 1 s.
- A backfill of a tag before this story (a stub checkout without `crates/spindle-kpi`, run as a
  case of the same script on the `kpi` job's guard step) prints `kpi: <tag> has no artefact lane
  (crates/spindle-kpi/Cargo.toml); nothing held` and exits 0 without building (D8).
- AGENTS.md § Cutting a release, step 3, names the take-in of D10 between opening the release pull
  request and merging it, and that the pull request merges only once its release workflow run is
  green on the head carrying the take-in; it names the recovery of D11 for a tag whose `kpi` job
  failed.
- `kpi/baseline/artefact.json` validates as `KpiBaseline` and holds one entry per variant of
  `spindle.kpi_artefact.Figure`; `spindle-kpi check` holds the lane (no "not held" line for
  `artefact`).
- On the pull request, the first release workflow run passes with the lane "not held" and uploads
  `kpi-measured` with all nine figures; after the take-in of D5, the next run shows the `kpi` job
  comparing all nine figures, the image figures included, naming the previous release tag it
  compared against, and passing; the report names each value beside the inventory figure where one
  exists.
- With a scratch change to the baseline that lowers one binary size by 2 %, `spindle-kpi check
  --measured <downloaded kpi-measured> --commit <that run's merge commit> --job release --lane
  artefact --against <the previous release tag>` (flags of `crates/spindle-kpi/src/main.rs:42-58`)
  fails with `kpi: worse
  artefact.release.<target>.published_binary_bytes` and reports nothing `stale`; shown in the
  report, not committed.
- No test added here runs longer than 60 s; the Gate test step stays within 120 s.

## Scope

Lines read at 49631a56b. Every line is **cited** or **inferred**.

- `.github/workflows/release.yml`: `pull_request` paths `:13-17` (D10), `ui` `:146-188`, `build` `:189-411` (archives uploaded
  `:403-410`), `image` `:490-591` (a size step and upload beside `:573-585`), new `kpi` job, `needs` and `if:` of
  `image-push` `:594-595`, `image-manifest` `:703-704`, `sign` `:807-808`, `publish` `:931-932` —
  cited
- `scripts/release-linux-binary.adversary-test.sh` — cited
- `kpi/baseline/artefact.json` (new) — cited
- `AGENTS.md` § Cutting a release `:237-262`, step 3 `:251-254` (D10, D11) — cited
- `scripts/kpi-catalogue.adversary-test.sh` lines 63-71, only if D1 B is chosen (D9) — cited
- `CHANGELOG.md` one line, not a scope entry — inferred
- Not touched: `crates/spindle-kpi/` (it records with `--bytes-of` and `--from-file` of
  `story:kpi-ratchet-check`); `ess/` and the generated projections (D9) — inferred
- Would collide with: any change to `release.yml` and its adversary script — inferred

## Delivered

Wave 50, unit U4, merged into wave/50 at 0ed92ee8c (unit 7d0c75209, adversary merge 220842c5b of a61dad5a7, round 2 9c24e03ef). The adversary's red cases were mutations of the workflow the release checks did not refuse: the kpi job's `IMAGE_RAN` set to skipped, so a tag run held 7 sizes instead of 9; `git describe` without `--abbrev=0`, comparing against main's tip; `continue-on-error` on the kpi job or its check step, which lets publishing run past a failed check. The checks now pin the kpi job's environment to its five bindings, compare at a distance from the tag, and refuse `continue-on-error` on the job and every step. The recovery of a red tag run in AGENTS.md says its take-in pull request merges once the Gate is green, since its own release run measures main.

Changed from the plan, during the wave:

- The existing case that expected two `targets=` lists expects three: the kpi job's list also equals the build matrix.
- The kpi job builds `spindle-kpi` in debug.
- `kpi/baseline/artefact.json` is taken in on the wave's pull request from its first release run (D5, D10).
