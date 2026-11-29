---
format: aep.planning-md/3
id: story:kpi-gate-binary-figure
kind: story
status: archived
title: The Gate holds the size of the x86_64-gnu release binary on every change
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
- depends_on: story:kpi-ratchet-check
revision: 3
transitions:
- {from: "draft", to: "archived", at: "2026-11-29T18:11:20Z", actor: "human:operator", revision: 3}
---
# The Gate holds the size of the x86_64-gnu release binary on every change

## Outcome

`task check` builds `b10x-spindle` for `x86_64-unknown-linux-gnu` in the release profile, stripped,
with the observe UI that `check:ui` built embedded, and writes its size as the figure
`artefact.gate.x86_64-unknown-linux-gnu.binary_bytes` (lane `artefact`, job `gate`, kind `exact`,
better `lower`), which `task check:kpi` holds. A change that grows the binary past its band fails
the pull request, before a release finds it.

Lines are read at 0ee48e922 (`wave/47`).

## Why

Epic: "Artefact figures: ... and the x86_64-gnu binary in the Gate". Measured (inventory § 2.3):
the x86_64-gnu binary 45 853 616 bytes at 0.37.0, 45 919 024 at 0.38.0; nothing in the Gate builds
the release profile today, and the release workflow is the first place a size is seen.

## Domain relations

- figure → baseline entry, one per id, owned by the baseline — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`; no ess/1 document declares it)
- figure → job: the Gate — inferable (inferred from `Taskfile.yml:91-96`; no ess/1 document
  declares it)

## Decisions

- D1 (default A): A, a task `kpi:gate-binary` runs `cargo build --locked --release --config
  profile.release.strip=true -p spindle-cli --bin b10x-spindle` after `check:ui` in `check`, the
  same strip setting `vm:guest-binaries` uses (`Taskfile.yml:245`), and writes the size with
  `spindle-kpi`; the Gate caches the release profile through the rust-cache it has (`ci.yml:126`).
  B: the figure is the musl `b10x-spindle` that `vm:guest-binaries` already builds in the
  Firecracker VM job, which is not a required check, so no build is added to the Gate. C: no Gate
  figure; the release workflow alone holds sizes (`story:kpi-release-artefact-figures`).
- D2: tolerance as `story:kpi-release-artefact-figures` D1: `percent: 1`, any shrink taken in; this
  departs from epic D2 (tolerance 0 for exact figures). With tolerance 0, nearly every code change
  would take a new size into the baseline, and two branches would conflict on that line.
- D3: the build is not `task build` (`Taskfile.yml:278-282`), which runs `task ui` again; it reuses
  `ui/dist` and `ui/dist-panel` from `check:ui` (`:268-276`).

## Acceptance

The Gate writes the size of the stripped x86_64-gnu release binary, and `task check:kpi` fails when it grows past its band.

- After `task check`, `target/kpi/measured/gate-binary.json` holds the figure and
  `kpi/baseline.json` holds it with `percent: 1`.
- The added build is timed on the workstation (an emptied `target/release`, and again warm) and in
  the Gate of the pull request (first and second run); the four times are reported, with the Gate
  job wall of both runs beside the inventory figures 457 s median and 548 s max, and the `slot
  status` header line of the moment of the workstation runs.
- The build runs in the pool without `slot --timeout` and ends within its 10 minutes; if it does
  not, the story stops and reports the time rather than naming a longer one.
- With a scratch change that embeds one 1 MiB file into the binary, `task check:kpi` fails with
  `kpi: worse artefact.gate.x86_64-unknown-linux-gnu.binary_bytes`; shown in the report, not
  committed.
- The Gate test step stays within 120 s; no test is added.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `Taskfile.yml`: `check` `:11-41` (after `check:ui` `:28`), new task `kpi:gate-binary` — cited
- `crates/spindle-kpi/src/measure/` (a size reader, unless `story:kpi-release-artefact-figures`
  landed `scripts/kpi-size.sh` first, which this task then calls) — inferred
- `kpi/baseline.json` — cited; `CHANGELOG.md` — inferred
- Not touched: `.github/workflows/ci.yml` (the Gate runs `task check`) — cited
- Would collide with: `story:kpi-test-figures` and `story:kpi-build-figures` (`check` list of
  `Taskfile.yml`), every lane story on `kpi/baseline.json` — inferred

## Withdrawn

Withdrawn after plan critics round 1 (2026-11-29), by the coordinator's decision 7: the story is
moved to `archived`, the lifecycle's state for a plan item that is not wanted (`draft -> archived`;
`rejected` is reachable only from `proposed`), and the `depends_on` edge of
`story:kpi-ci-job-figures` to it is removed. No other story depends on it.

The release workflow holds every artefact size before it publishes
(`story:kpi-release-artefact-figures`, among them the x86_64-gnu binary as published), and a
release follows each wave, so a size that grows is refused before it ships. The epic's Outcome no
longer names "the x86_64-gnu binary in the Gate".

The findings of round 1 on this story are answered by the withdrawal:

- design, blocker (`D1`): the Gate would have compiled `spindle-cli` and its workspace crates at
  opt-level 3 on every run (the pinned rust-cache caches no workspace crate) with no bound on the
  Gate wall; no release build is added to the Gate or to `task check`.
- design, warning, and parallel safety, warning (the size writer chosen by which story lands
  first): there is one writer, `spindle-kpi record --bytes-of` of `story:kpi-ratchet-check`, and the
  release workflow is the only caller for sizes.
- scope note (a stripped Gate binary against the unstripped published one, under the same cited
  sizes): only the published binary is measured, named `published_binary_bytes`.
