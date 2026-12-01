# Wave 55

**In progress.** Planned by the coordinator on 2026-12-01. One feature story of `epic:split-run`:
a front process serves a split run's whole surface and forwards each command or view to the
component process that accepts or owns it, passing the proven caller on as a trusted proxy.

Integration branch `wave/55`, forked from `main` after release 0.48.0. Release 0.49.0 follows this
wave.

`story:cross-component-view-refused` depends on this story and joins a later wave.
`story:spec-inputs-through-symlinks` waits for the ESS loader to accept links that resolve inside
the specification directory.

## Selection

- `story:front-ingress` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:front-ingress` | `crates/spindle-cli/src/front.rs` (new), `cli.rs` (`--front`, `--front-secret`, `RunComponent`'s conflicts), `main.rs`, `component.rs`, `serve.rs`, `crates/spindle-ingress/src/listener.rs`, `crates/spindle-target/src/process.rs`, the `front` cases and their fixture, `docs/design/spindle.md`, `AGENTS.md`, `website/docs`, `crates/spindle-docs/src/status.rs`, `CHANGELOG.md` |

One unit, in its own worktree from `wave/55`. The coordinator writes the amendment of
`architecture-decision-record:http-caller-proof` (the front as a caller source) and its `decides`
edge at the unit's merge.
