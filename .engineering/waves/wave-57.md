# Wave 57

**In progress.** Planned by the coordinator on 2026-12-01. The next story of
`epic:runtime-observability-depth` now that `epic:split-run` is delivered: every component
process of a split run answers `/__spindle/metrics`, `/__spindle/metrics/families`,
`/__spindle/requests` and `/__spindle/topology` for its own component, on its ingress or on an
`--observe-listen` address, and times its own admission.

Integration branch `wave/57`, forked from `main` after wave 56 (pull request 155). Release 0.51.0
follows this wave.

`story:spec-inputs-through-symlinks` waits for the ESS loader to accept links that resolve inside
the specification directory.

## Selection

- `story:component-process-observe` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:component-process-observe` | `crates/spindle-cli` (`cli.rs`, `main.rs`, `component.rs`), `crates/spindle-ingress/src/observe/topology.rs`, `crates/spindle-host` (`host/component.rs`, `host/reader.rs`, `host.rs`), the CLI, ingress and host cases, `website/docs/concepts/observe.md`, `website/docs/examples/rally.md`, `docs/design/observe.md`, `AGENTS.md`, `CHANGELOG.md` |

One unit, in its own worktree from `wave/57`.
