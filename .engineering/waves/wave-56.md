# Wave 56

**In progress.** Planned by the coordinator on 2026-12-01. The last open story of
`epic:split-run`: in a split run, a view whose answer reads an entity owned by a component in
another process is refused by name before any row is read, its route answers `501`, and the
component and the front name it at start.

Integration branch `wave/56`, forked from `main` after wave 55 (pull request 153). Release 0.50.0
follows this wave.

`story:spec-inputs-through-symlinks` waits for the ESS loader to accept links that resolve inside
the specification directory.

## Selection

- `story:cross-component-view-refused` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:cross-component-view-refused` | `crates/spindle-host` (`host.rs` view check and `reads_reaching`, `host/reader.rs`, `lib.rs`), `crates/spindle-ingress/src/surface.rs` (`route()` view arm), `crates/spindle-cli` (`component.rs`, `front.rs`, `main.rs`), the new `split-view` fixture, the host, ingress and CLI cases, `website/docs/concepts/specification.md`, `docs/design/spindle.md`, `AGENTS.md`, `CHANGELOG.md` |

One unit, in its own worktree from `wave/56`.
