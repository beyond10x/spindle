# Wave 60

**In progress.** Planned by the coordinator on 2026-12-01. The second story of the tracing set of
`epic:runtime-observability-depth`: a served run given `--observe-traces` keeps one span tree per
recorded request (ingress, command, store, view, binding and external spans, in the nouns wave 59
specified), names its trace id in the request record and answers it at a reserved route. Every
trace it writes passes the trace rules of wave 59. `story:otlp-trace-export` and
`story:trace-crosses-processes` follow in later waves.

Integration branch `wave/60`, forked from `main` after release 0.53.0. A release follows this wave.

## Selection

- `story:request-span-tree` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:request-span-tree` | `crates/spindle-telemetry` (`counters.rs`, `lib.rs`, a new `spans.rs`), `crates/spindle-host/src/host.rs`, `crates/spindle-ingress` (`observe.rs`, a new `observe/traces.rs`, `router.rs`, `listener.rs`, `surface.rs`), `crates/spindle-cli` (`cli.rs`, `main.rs`, `serve.rs`, `decisions.rs`), `ess/domains/observe.yaml` and its generated trees, `ui/src/api/shapes.ts`, the cases of each crate, `docs/design/observe.md`, `website/docs`, `README.md`, `AGENTS.md`, `CHANGELOG.md` |

One unit, in its own worktree from `wave/60`.
