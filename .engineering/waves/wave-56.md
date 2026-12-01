# Wave 56

**In progress.** Planned by the coordinator on 2026-12-01. The last open story of
`epic:split-run` (U1): in a split run, a view whose answer reads an entity owned by a component in
another process is refused by name before any row is read, its route answers `501`, and the
component and the front name it at start. U2 is a lane defect of `epic:kpi-ratchet`, taken on the
operator's decision: the PostgreSQL lane's paused-leader case ran 18.0 s against its 15 s
per-test bound on CI run 46648713164; it runs the store's 10 s transaction bound at 3 s.

Integration branch `wave/56`, forked from `main` after wave 55 (pull request 153). Release 0.50.0
follows this wave.

`story:spec-inputs-through-symlinks` waits for the ESS loader to accept links that resolve inside
the specification directory.

## Selection

- `story:cross-component-view-refused` (U1)
- `story:postgres-lane-lease-case-headroom` (U2)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:cross-component-view-refused` | `crates/spindle-host` (`host.rs` view check and `reads_reaching`, `host/reader.rs`, `lib.rs`), `crates/spindle-ingress/src/surface.rs` (`route()` view arm), `crates/spindle-cli` (`component.rs`, `front.rs`, `main.rs`), the new `split-view` fixture, the host, ingress and CLI cases, `website/docs/concepts/specification.md`, `docs/design/spindle.md`, `AGENTS.md`, `CHANGELOG.md` |
| U2 | `story:postgres-lane-lease-case-headroom` | `crates/spindle-kernel/src/postgres.rs` (`Database` and the bound check in `PostgresStore::open`), `crates/spindle-cli/src/database.rs` (the setting `database_transaction_timeout`), the PostgreSQL cases in `crates/spindle-cli/tests/spindle-cli/postgres.rs` and `postgres/replicas.rs`, `crates/spindle-kernel/tests/spindle-kernel/postgres.rs`, `kpi/baseline/test.json`, `website/docs/concepts/environment-and-admission.md`, `CHANGELOG.md` |

Two units, each in its own worktree from `wave/56`; they share no source file. Both move
`test.workspace.tests` in `kpi/baseline/test.json` and add a `CHANGELOG.md` entry: each unit takes
its own count, and the coordinator takes the count once on the integration commit after both merge.
