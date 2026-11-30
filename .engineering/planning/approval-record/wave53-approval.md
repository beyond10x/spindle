---
format: aep.planning-md/3
id: approval-record:wave53-approval
kind: approval-record
status: accepted
title: Wave 53 holds the CI job wall times
relations:
- decides: story:kpi-ci-job-figures
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-30T10:27:35Z", actor: "human:operator", revision: 2}
---
Wave 53 takes `story:kpi-ci-job-figures` (U1). The coordinator approved it on 2026-11-30 under the owner's standing order that spindle keeps moving and the owner's order that spindle holds key figures it never goes below, CI included (`epic:kpi-ratchet`).

U1 measures the wall time of the Gate, macOS and Build documentation jobs from a start step before the checkout to a wall step that records `ci.<job>.wall_ms` and runs `spindle-kpi check --job <job> --lane ci --against HEAD^1`, against `kpi/baseline/ci.json`. A run whose Rust cache was not restored is reported as not held.

Plan review: revision 5 was approved by four critics against an older tree. A scoper re-read it at a981cd904 (`wave/52` closed) and found moved line references, that the docs job's last step runs only on `main`, that a cold Rust cache moves macOS from 174-320 s to 1174-1179 s, that `spindle-kpi` is not built in the macOS job, and that no `main` run holds wave 52's steps. Revision 6 adds decisions D10-D14: the docs wall step before Upload, `id: cache` and "not held" on a cache miss, the seed runs, improved-not-taken answered by a re-seed, and the macOS end time taken before `spindle-kpi` compiles. Design, parallel safety and scope approved revision 6 in round 7. Acceptance asked for a check of the docs `measured_by` rewrite. Revision 7 adds it, seeds the Gate from re-runs of the pull request's own job (wave 52 changed the Gate's `task check`), and states that all three wall steps call `spindle-kpi` through `cargo run`. Acceptance and design approved revision 7 in round 8.

A band wider than the catalogue's may be taken under this record and is named in the unit's report.
