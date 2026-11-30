---
format: aep.planning-md/3
id: story:kpi-take-refuses-an-empty-measurement
kind: story
status: draft
title: kpi:take and kpi:check refuse a measurement directory that holds no figure of their lanes
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
- informed_by: story:kpi-release-artefact-figures
revision: 1
---
# kpi:take and kpi:check refuse a measurement directory that holds no figure of their lanes

## Outcome

`spindle-kpi take` and `spindle-kpi check` (and `task kpi:take`, `task check:kpi`) refuse with a non-zero exit, naming the directory and the lanes, when the measurement directory holds no figure of the lanes they were given, or does not exist. Today `take` exits 0, prints nothing and writes nothing.

## Why

Found taking the release artefact baseline on wave 50's pull request: `task kpi:take LANES=artefact MEASURED=target/kpi/release-measured` exited 0 with no line, because a build node receives the tree without `target/` and the directory was empty there. A take that silently writes nothing looks like a take that found nothing better, and the baseline stays as it was.

## Acceptance

- `take` and `check` with a missing directory, and with a directory holding no file of the given lanes, exit non-zero and name the directory and the lanes; a case for each fails before the change.
- A directory holding figures of the given lanes is taken and checked as before.
- The rustdoc of both commands and `AGENTS.md`'s KPI section say where a measurement directory must sit for a pooled run (outside `target/`).
