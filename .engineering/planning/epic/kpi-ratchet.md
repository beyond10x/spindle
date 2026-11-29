---
format: aep.planning-md/3
id: epic:kpi-ratchet
kind: epic
status: draft
title: Key figures declared in the specification, and no change makes one worse
summary: spindle.kpi declares runtime, test, build, CI, artefact and docs figures; a committed baseline and task check:kpi in the required jobs hold each one
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

- A types-only ESS domain `spindle.kpi` declares each key figure: its id, lane (`runtime`,
  `test`, `build`, `ci`, `artefact`, `docs`), unit, direction (lower or higher is better), how it
  is measured, and its tolerance (0 for a figure counted exactly, a band for a wall clock). A
  committed baseline (`kpi/baseline.json`) holds each figure's value and validates against the
  domain's schema.
- One check, `task check:kpi`, compares a run's measurements with the baseline and fails on: a
  figure worse than its baseline beyond its tolerance; an improvement not taken into the baseline
  in the same change; a figure missing; a baseline made worse against `main` without a decision id
  in the baseline. It runs inside the jobs CI already requires (Gate, macOS, Build documentation)
  and in `task check`; no required check, ruleset or policy changes.
- Runtime figures counted exactly on a fixed workload (rally's scenario and the notes fixture):
  store rows and bytes written per command, host turns per command, bytes per envelope,
  allocations per command, log calls per bulk write.
- Test figures: test count and skipped count (no test is lost), the test step's time, the slowest
  test, the PostgreSQL run's time.
- Build figures: the Gate's test-build time, compile units, packages and duplicate crate versions
  in `Cargo.lock`.
- CI figures: each required job's wall time, measured by a last step of the job from the job's
  start.
- Artefact figures: the stripped binary per target, the image per platform, the UI bundle, checked
  in the release workflow before it publishes, and the x86_64-gnu binary in the Gate.
- Docs figures: the docs build and the generated-page check's time.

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
- D2: exact figures have tolerance 0. A wall-clock figure's band is set from the spread of the last
  20 `main` runs, recorded beside the figure.
- D3: budget defects found by the measurement come first: the macOS lanes get the 60 s / 120 s
  bounds, and the generated-page check stops compiling `spindle-cli` uncached.

## Not in this epic

- Figures of a deployed system declared per model (an SLO on a command's latency in a user's
  specification): a later epic, once these figures hold for spindle itself.
