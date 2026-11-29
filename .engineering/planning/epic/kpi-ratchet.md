---
format: aep.planning-md/3
id: epic:kpi-ratchet
kind: epic
status: proposed
title: Key figures declared in the specification, and no change makes one worse
summary: spindle.kpi and per-lane enums declare runtime, test, build, CI, artefact and docs figures; a committed baseline per lane and spindle-kpi check in the required jobs hold each one
relations:
- serves: vision:spindle
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T18:23:05Z", actor: "human:operator", revision: 8}
---
## Outcome

- The specification declares each key figure. A types-only ESS domain `spindle.kpi`
  (`ess/domains/kpi.yaml`) declares the shared types: lane (`runtime`, `test`, `build`, `ci`,
  `artefact`, `docs`), job, unit, direction (lower or higher is better), kind, tolerance, spread,
  and the catalogue, baseline and measurement documents. Each lane's figures are the variants of an
  enum `spindle.kpi_<lane>.Figure` in a domain file of its own (`ess/domains/kpi-<lane>.yaml`).
  Each figure's lane, job, unit, direction, how it is measured and its tolerance (0 for a figure
  counted exactly, a band for a wall clock) are an entry of the lane's catalogue
  `ess/kpi/<lane>.json`, which validates against `spindle.kpi.KpiCatalogue`. A committed baseline
  per lane, `kpi/baseline/<lane>.json`, holds each figure's value and validates against
  `spindle.kpi.KpiBaseline`. Every figure this epic names is declared, with its catalogue entry,
  before any lane measures it; each lane's change records its figures and adds their baseline
  values. A figure added later is an enum variant, a catalogue entry and a baseline value in one
  change.
- One program, `spindle-kpi`, records every measurement (with its commit, and its run on CI) and
  checks them; `task check:kpi` compares a run's measurements with the baseline and fails on: a
  figure worse than its baseline beyond its tolerance; an improvement not taken into the baseline
  in the same change; a figure missing; a measurement of another commit or run; in a lane that has
  a baseline, a figure whose enum variant, catalogue entry and baseline value do not match; a
  baseline made worse against `main`
  without a decision id in the baseline. Each check step holds the figures of its own job and
  lanes. It runs inside the jobs CI already requires (Gate, macOS, Build documentation) and in
  `task check`; no required check, ruleset or policy changes.
- Runtime figures counted exactly on a fixed workload (rally's scenario and the notes fixture):
  store rows and bytes written per command, host turns per command, bytes per envelope,
  allocations per command, log calls per bulk write.
- Test figures: test count and skipped count (no test is lost), the test step's time, the slowest
  test, the PostgreSQL run's time.
- Build figures: the Gate's test-build time, packages and duplicate crate versions in
  `Cargo.lock`. No compile-unit figure: stable cargo has no count of compile units, and the count
  of the resolved graph repeats the lock's package count (`story:kpi-build-figures` D2).
- CI figures: each required job's wall time, measured by a last step of the job from the job's
  start.
- Artefact figures: the binary per target as published in the release archive (not stripped), the
  image per platform, the UI bundle, checked in the release workflow before it publishes. The Gate
  builds no release binary.
- Docs figures: the docs build and the generated-page check's time.
- A wall-clock figure's baseline is seeded in the change that adds it, from runs read when that
  change is implemented, so its pull request holds a baseline.

## Why

The owner, 2026-11-29: "make sure we have kpis on our spec where it makes sense ... Then make sure
we never go below it - not only runtime, also CI, build-time, etc".

Measured the same day on `main` (last 20 runs): Gate 457 s median, 548 s max; macOS 278 s median,
1738 s max, its lanes unbounded; Build documentation 408 s median, its generated-page check 499 s
uncached; the test step 72 s median, 89.9 s max of its 120 s bound; the PostgreSQL run 69 to 80 %
of its 100 s bound. No benchmark, no performance baseline and no ratchet runs in CI today;
`website/ux/core/ratchet.ts` is the one ratchet in the tree and runs nowhere.

## Decisions

- D1: the declaration is spindle's own domain `spindle.kpi`, generated and drift-checked like the
  observe domain; the sibling `ratchet/1` format is not used while its CLI answers "unavailable"
  (0.0.5). The domain's names follow `ratchet/1` where they overlap, so a later move is a rename.
- D2: exact figures have tolerance 0, with one stated exception: the artefact sizes take a 1 % band
  (`story:kpi-release-artefact-figures` D1), because every merged change moves a size a little. A
  wall-clock figure's band is set from the spread of the last 20 `main` runs, read when the story
  that adds the figure is implemented and recorded beside the figure.
- D3: budget defects found by the measurement come first: the macOS lanes get the 60 s / 120 s
  bounds, and the generated-page check stops compiling `spindle-cli` uncached.
- D4 (plan critics round 1): the Gate builds no release binary; the release workflow holds every
  artefact size before it publishes, and a release follows each wave. One baseline file per lane,
  and the figures in per-lane enums of the specification with a catalogue under `ess/kpi/`, all
  declared by `story:kpi-catalogue-specified` so the lane stories touch no ESS source.

## Not in this epic

- Figures of a deployed system declared per model (an SLO on a command's latency in a user's
  specification): a later epic, once these figures hold for spindle itself.
