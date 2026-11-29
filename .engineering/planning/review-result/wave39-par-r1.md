---
format: aep.planning-md/3
id: review-result:wave39-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 39
relations:
- reviews: story:process-tests-hold-their-ports
- reviews: story:stdin-sigterm-cleanup-steady
- reviews: story:feed-wait-under-load
- reviews: story:store-and-kernel-durations
- reviews: story:readiness-test-steady-under-load
revision: 1
---
approve

All five units are safe to run in parallel as the wave page says. U1 to U4 share only `CHANGELOG.md`, and the page names that. U5 writes no file. No finding.

Per story:
- `story:process-tests-hold-their-ports` (U1): approve. It lands on `processes.rs` and `adversary_processes2.rs` only (`tests/spindle-cli/`). No other unit's scope names either file. The loopback hosts it takes, `127.53.2.n` and `127.53.3.n`, are free. The taken ones are `127.53.0.n` (`adversary_processes.rs:8,60`), `127.54.35.n` (`adversary_w35_u1.rs:4,26`) and a connect-only `127.53.1.8` (`spindle-host/tests/spindle-host/adversary_w30_u8.rs:364`). It reads `.config/nextest.toml` and `adversary_processes.rs` without editing them. `MATCH_WITHIN` is at `processes.rs:25` and `adversary_processes2.rs:27`, as cited.
- `story:stdin-sigterm-cleanup-steady` (U2): approve. Its code change is `crates/spindle-cli/src/main.rs`, the open at `:1027`, the handler at `:1022` and `removed_on_signal` at `:1180`. U4 touches no `spindle-cli/src` file, because its `Host::with_stores` path at `serve.rs:557` is only read, and `admit` keeps its signature. `crates/spindle-kernel/src/sqlite.rs:378-384` is read, not edited, so U3's edits to `sqlite.rs` don't collide with it. `adversary_unserved.rs` is in no other scope. The `CHANGELOG.md` `### Fixed` overlap with U3 is named on the wave page.
- `story:feed-wait-under-load` (U3): approve.
  - `trait Log` has only two implementors, `SqliteEventStore` (`sqlite.rs:2297`) and `PostgresEventStore` (`postgres.rs:1388`), both in spindle-kernel. A new `Log` method therefore reaches nothing in U4's `spindle-telemetry` `CountingStore`.
  - U3's spindle-host test file is `postgres.rs` (`main.rs:100`). U4's are `telemetry.rs` and `supplied.rs` (`main.rs:116,118`). They sit in one test binary but in different files.
  - Only U3 edits `.config/nextest.toml` and `scripts/gate-scripts.adversary-test.sh`. U1 and U2 only read the 60 s kill from it.
- `story:store-and-kernel-durations` (U4): approve. Its surface is `spindle-telemetry`, `host.rs`, `admission.rs`, `host/reader.rs`, `metrics.rs`, `families.json`, `ess/domains/observe.yaml` and generated files, and docs. None of these is in another unit's scope.
  - The new `Record` variants don't reach other crates. `Record::Command` is unchanged, and the other crates that build it (`spindle-firecracker` `guest.rs:314`, `spindle-qemu` `probe.rs:182`, `spindle-target` fixture `:59`) are unaffected.
  - Its `depends_on` edges to `story:observe-label-vocabulary` (implemented) and `story:metric-families-route` (active, wave 38) point outside the set. Wave 38 is merged before this wave forks, so no in-set ordering is needed.
- `story:readiness-test-steady-under-load` (U5): approve. It names a surface and writes nothing. `ceb90c3e4` is an ancestor of this tree. `Seeding::end` publishes at `crates/spindle-cli/src/seed.rs:926` before the end line at `:939`. Its one read is the closing test run, which only needs the merged tree. No other unit writes state it reads.

**What I read:** the wave page, the five story bodies, `aep plan artifact graph` (grep for the five ids), and `.config/nextest.toml`. I also ran `git grep` for `Log`, `WITHHOLDS`, `Record::`, `FAMILIES`, `families.json`, `MATCH_WITHIN`, `127.5x` hosts and `SqliteStore::open`, and read the stdin test at `adversary_unserved.rs:349-377` and `serve.rs:540-575`.

**Surfaces:** I established 3 of 5 units from cited surfaces, 2 (U3, U4) from a mix of cited and inferred, and 0 were unplaceable. I traced one acceptance read to an in-set producer: U5's `seed::readiness` run reads the merged tree. No in-set producer feeds it, so there is no `depends_on` edge to record (0 of 0).

**Not established:**
- U3's `task check:postgres` 10-run proof and U1's 20-run load proof run on a shared lane and pool. Other units' new tests add load to them, but that is not a file collision.
- The `CHANGELOG.md` `### Fixed` appends by U2 and U3 will conflict textually at merge. The page names this and the merge order.
- Out of my lane, for the scope critic: U4's scope doesn't list `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs`, `adversary_w38_u2.rs` and `ui/src/api/types.test.ts`. They read `families.json` and may need edits when four families are added. No other unit touches them, so they don't affect parallel safety.

```findings
[]
```
