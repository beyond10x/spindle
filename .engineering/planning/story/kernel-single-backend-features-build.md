---
format: aep.planning-md/3
id: story:kernel-single-backend-features-build
kind: story
status: implemented
title: spindle-kernel builds with one storage backend feature alone
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-kernel/src/postgres.rs
- confidence: cited
  path: crates/spindle-kernel/src/sqlite.rs
- confidence: cited
  path: crates/spindle-kernel/tests/spindle-kernel
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T04:50:15Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T04:50:15Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T07:29:40Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
## Outcome

`spindle-kernel` builds, and its tests compile, with only the `postgres` feature and with only the
`sqlite` feature, without a warning. `task check` checks both feature sets in a step of its own,
so a break of either shows in the local gate and on the forge.

## Why

Found by wave 39's U3 implementor. With `postgres` alone the library fails on `FEED_PAGE`: it is
gated on `sqlite` (`crates/spindle-kernel/src/sqlite.rs:153-154`), but `groups_after` uses it
(`:1960`) and is built with either backend. The import `use eventlog_core::EventStore;` (`:45`)
has no gate and is unused with `postgres` alone. About 23 test modules use `SqliteStore` or
`eventlog_sqlite` without a gate. The kernel's default features are both backends
(`crates/spindle-kernel/Cargo.toml:12`), and a workspace build merges features, so no gate built
one backend alone and the break went unseen.

## Acceptance

- `cargo clippy -p spindle-kernel --no-default-features --features postgres --all-targets --locked -- -D warnings`
  exits 0, and the same with `--features sqlite` exits 0.
- `task check` runs a new task `check:the_kernel_builds_on_one_backend` after the workspace clippy
  line (`Taskfile.yml:38`) and before the test step (`:39`). It runs both commands above, one after
  the other, and sets no `RUSTFLAGS` and no `CARGO_*` variable.
- Red run shown: with `FEED_PAGE` gated on `sqlite` again, `task check:the_kernel_builds_on_one_backend`
  exits non-zero and names `FEED_PAGE`.
- `cargo nextest run --locked -p spindle-kernel` with the default features runs as many tests as
  before the change.
- The report names the time of the new step, cold and warm. It ends within the pool's 10 minutes.

## Decided when scoped

The coordinator took each option on 2026-11-29.

- D1 A: `FEED_PAGE` loses its `sqlite` gate and the word SQLite in its doc (`sqlite.rs:152`). The
  `EventStore` import gets `#[cfg(feature = "sqlite")]`.
- D2 A: the test modules are gated in `crates/spindle-kernel/tests/spindle-kernel/main.rs`, on the
  backend each needs. `adversary_state_move` (`main.rs:44`) needs both backends. `adversary_w33_u4`
  (`main.rs:69`) uses `PostgresStore` and `Database` at `:594-609` under a `sqlite` gate and gets a
  gate inside the file for those lines. `adversary_postgres_scan.rs:16` imports `SqliteStore`
  inside a `postgres` module and gets the same.
- D3 A: clippy with `-D warnings`, not `cargo check`, because `cargo check` exits 0 with the unused
  import.

## Scope

Derived 2026-11-29 by `story-scoper` at 96bde3947, by reading only. Every line is **cited** (read
from the story or the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-kernel`, the cfg gates of `src/sqlite.rs` and the module list
  of its one test binary — cited
- **Files:** `crates/spindle-kernel/src/sqlite.rs:45` and `:152-154` — cited
- **Files:** `crates/spindle-kernel/tests/spindle-kernel/main.rs:44`, `:69` and the module list —
  cited
- **Files:** test modules under `crates/spindle-kernel/tests/spindle-kernel/` that do not compile
  with `postgres` alone: adversary, adversary_append, adversary_deletes, adversary_scan_version,
  adversary_secondary_effects, adversary_set_outcomes, adversary_store_contract,
  adversary_w25_mint_r2, adversary_w26_u1, adversary_w30_u11, adversary_w32_u3, affects_each,
  deletes, deployment, held_null, resting_rows, scan, secondary_effects, set_outcomes,
  state_change, store_contract, where_selected_values, and `adversary_postgres_scan.rs:16` — cited
- **Files:** `Taskfile.yml:38-39`, a new task in `check` — cited
- **Also likely:** `crates/spindle-kernel/src/postgres.rs`, a warning with one backend alone —
  inferred, none found by reading
- **Documents:** none
- **Would collide with:** U1 `story:feed-turn-wait-under-long-hold` in `sqlite.rs`: this story
  edits `:45` and `:152-154` only, U1 the feed reads (`:1306-1651`). U2
  `story:vm-guest-binaries-built-by-check-vm` in `Taskfile.yml`: this story edits `check`
  (`:38-39`), U2 `check:vm` (`:234-237`).
- **Safety fact:** no workspace crate enables `postgres` alone. Only `spindle-host`'s library
  build selects the kernel with `sqlite` alone (`crates/spindle-host/Cargo.toml:13`, `:27`). The
  gates change no default or workspace build. Unproven.
- Not established: whether the library builds without a warning with `sqlite` alone (nothing found
  by reading), and the cost of the new step.

## Delivered

Wave 40, unit U4, merged into wave/40 at ef2cdaeeb (unit 25813e58f, adversary 3c9678f35). The adversary found nothing: the kernel with no backend, `spindle-host` without default features and the crates that build the kernel bare all lint clean.

Changed from the plan, during the wave:

- `FEED_PAGE` lost its sqlite gate, because the feed reads of either backend use it. The `EventStore` import gained one. 22 test modules are gated on `sqlite`, and `adversary_state_move` on both.
- `task check` runs the new step `check:the_kernel_builds_on_one_backend` before the test step. With `FEED_PAGE` gated on sqlite again it fails (E0425). Warm, the step costs under half a second of cargo.
- `CHANGELOG.md` was outside the planned scope and was added.
