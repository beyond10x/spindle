---
format: aep.planning-md/3
id: story:readiness-test-steady-under-load
kind: story
status: implemented
title: The seed readiness test passes on a loaded workstation
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: crates/spindle-cli/src/seed.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/seed/readiness.rs
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T02:20:36Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-29T02:20:36Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-29T04:21:10Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
## Outcome

`seed::readiness::a_readiness_route_answers_200_only_after_the_seed_ends` passes on a loaded
workstation: it waits for the seed by an observable state, not a fixed time, and the run publishes
the ended state before it writes the seed's end line.

## Why

Found during wave 30's U8 correction round: it failed once in a full spindle-cli run with
`{"ready":false,"seed":"running"}` and passed 5 of 5 alone. Wave 31's U7 adversary found the cause:
the seed wrote its end line before it published the state, so the test could read `running` after
the end line.

Fixed by ceb90c3e4 ("fix(seed): publish the ended state before the seed's end line", 2026-11-28),
which is on `main`: `Seeding::end` publishes `Ended` (`crates/spindle-cli/src/seed.rs:926`) before
it writes the end line (`:939-948`) on the same thread. Its commit message reports 20 runs in a row
at a 1-minute load of 42 to 54 in a 4-CPU slice, against 5 of 7 failing with the old order and a
300 ms gap. The test waits for the desk channel (`seed/readiness.rs:132-134`) and the end line
(`Served::ended`, `tests/spindle-cli/seed.rs:122-124`, a 10 s `ANSWER` deadline at `:38`); the
readiness route now also answers `"stopping"` (`crates/spindle-ingress/src/health.rs:166`).

## Acceptance

- ceb90c3e4 is an ancestor of the wave's integration branch, and `seed.rs` publishes before it
  writes the end line (`:926` before `:939`).
- The 7 `seed::readiness` tests (`seed/readiness.rs:74, 116, 156, 181, 224, 269, 309`) pass in one
  run through the pool at the wave's close, each under 60 s; that run and ceb90c3e4 are recorded as
  `test_result` evidence.
- The test still fails when the readiness route answers `200` before the seed ends: it asserts
  `503` while an entry is held (`seed/readiness.rs:136`).

## Scope

Derived 2026-11-29 by `story-scoper` at 9e4fdd80f. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-cli`, the seed run's end and its readiness tests; no code
  changes in this wave — cited
- **Files:** `crates/spindle-cli/src/seed.rs:918-948` (`Seeding::end`: `publish()` at :926, the end
  line at :939-948) — cited
- **Files:** `crates/spindle-cli/tests/spindle-cli/seed/readiness.rs:116`
  (`a_readiness_route_answers_200_only_after_the_seed_ends`) — cited
- **Also likely:** `crates/spindle-cli/tests/spindle-cli/seed.rs:101-124` (`Served::line`,
  `Served::ended`) — inferred, read only
- **Would collide with:** nothing in this wave; it writes no file — inferred
- **Safety fact:** `SeedState::publish` sets the value under a mutex every later read sees
  (`crates/spindle-ingress/src/health.rs:93-100`), and `ready` answers 200 for any state other than
  `running` (`health.rs:163-170`), so a reader that has seen the end line gets 200; `cut()`
  (`seed.rs:843-856`) and `step()` (`:1001`, `:1073`) keep the same order — unproven

## Decided when scoped

Each option below is the scoper's default A, taken by the coordinator on 2026-11-29.

- D1 the story closes on ceb90c3e4 and one pool run of the 7 `seed::readiness` tests at the wave's
  close; the 20-run load proof is the one ceb90c3e4's message records, not run again.
- D2 no new test pins publish-before-line; the 7 integration tests caught the old order.
- D3 the Why is rewritten to cite `seed.rs:918-948` and ceb90c3e4.

## Delivered

Wave 39, close-out U5, no unit: the fix ceb90c3e4 (`seed.rs` publishes before it writes the end line) was already on main and is an ancestor of wave/39. The 7 `seed::readiness` tests ran in the wave's gate through the pool, recorded as test_result evidence.
