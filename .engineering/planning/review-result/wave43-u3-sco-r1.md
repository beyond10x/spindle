---
format: aep.planning-md/3
id: review-result:wave43-u3-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 43 U3
relations:
- reviews: story:concurrent-reads-deadline-case-steady
revision: 1
---
Verdict: approve, no findings (scope and parallel safety).

The order's 4 promises are met: in wave 43, next to the QEMU pair story, fixed in the test, no production code. Shared files: only `CHANGELOG.md` `### Fixed` with U2 (U3's line after U2's); wave 44's stories touch no file of this story.

Notes passed on: `joins` has other callers (`:409`, `:567`, `:611`), and through `small_view_not_paid_for` the PostgreSQL tests run it too (`postgres.rs:132`, `:382`); the story should say those keep working. `wave-44.md:7` says wave/44 forks once wave 43's gate is green, while it forked at 77d4de07a.
