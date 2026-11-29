# Wave 39

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. All stories serve vision:spindle.

Integration branch `wave/39`, forked from `main` after release 0.32.0 merges. The scopers read
9e4fdd80f (wave 38's head, PR 119); every line number in the stories is read there. Release 0.33.0
follows this wave: it changes the product.

## Selection

No accepted story was left in the backlog. The coordinator took test-budget fixes first, then the
next step of the observability chain:

- `story:process-tests-hold-their-ports` (U1): a test-budget fix. Two process test files drop the
  ports they hand a child before the child binds them. Accepted addition: their match bounds
  (120 s and 180 s) come under the runner's 60 s kill.
- `story:stdin-sigterm-cleanup-steady` (U2): a test-budget fix with a product cause. The stdin run's
  store open can make its temporary directory again after SIGTERM removed it.
- `story:feed-wait-under-load` (U3): a test-budget fix. A PostgreSQL feed read fails at a fixed
  30 s while long scans hold older transactions; the lane now fails any test over 15 s.
- `story:store-and-kernel-durations` (U4): the next step of `epic:runtime-observability-depth`
  after `story:metric-families-route` (wave 38). Narrowed to the store and decision timing; the
  request histogram's labels and the admission gauge are split off as
  `story:request-histogram-operation-labels` and `story:admission-durations` (drafts, not in this
  wave; both run after U4).
- `story:readiness-test-steady-under-load` (U5): a close-out with no code. Its fix, ceb90c3e4, is
  already on `main`; the wave runs its 7 tests once and records the evidence.

Left out: `story:egress-tests-steady-under-load` stays draft. The 10 s lane wait it names is gone
(the lane's egress tests wait 20 s or 30 s), and the lane's 15 s per-test limit covers the rest.

Each story was scoped by one `story-scoper`. Each story's `## Scope` holds its surface and its
`## Decided when scoped` the options taken (every default A).

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:process-tests-hold-their-ports` | `crates/spindle-cli/tests/spindle-cli/processes.rs`, `adversary_processes2.rs` (test-only) |
| U2 | `story:stdin-sigterm-cleanup-steady` | `crates/spindle-cli/src/main.rs` (the stdin run's state and signal thread), `crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs`, `CHANGELOG.md` |
| U3 | `story:feed-wait-under-load` | `crates/spindle-kernel/src/sqlite.rs` (`LogStore::published`), `crates/spindle-kernel/src/postgres.rs`, the spindle-kernel PostgreSQL tests, `crates/spindle-host/tests/spindle-host/postgres.rs`, `.config/nextest.toml` (the postgres profile's order), `CHANGELOG.md` |
| U4 | `story:store-and-kernel-durations` | `crates/spindle-telemetry` (`kernel.rs`, `port.rs`, `counters.rs`, `catalogue.rs`), `crates/spindle-host/src/host.rs` (`Host::execute`), `crates/spindle-ingress/src/observe/metrics.rs`, `ess/fixtures/observe/metrics/families.json`, spindle-cli tests `observe.rs`, spindle-host tests, docs, `README.md`, `CHANGELOG.md` |
| U5 | `story:readiness-test-steady-under-load` | no file; a test run at close |

U1 to U4 are built in parallel. They share only `CHANGELOG.md`, where U2, U3 and U4 append under
`[Unreleased]` (U2 and U3 under `### Fixed`, U4 under `### Added`); the later merge keeps both
sides. U1 writes no CHANGELOG entry: it changes only tests. Merge order U1, U2, U3, U4. No unit
changes the `spindle.observe` model or its generated projections. U5 runs after the merges, in the
close.
