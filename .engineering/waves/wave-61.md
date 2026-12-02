# Wave 61

**In progress.** Planned by the coordinator on 2026-12-02. The third story of the tracing set of
`epic:runtime-observability-depth`: a served `run` that traces exports each trace over OTLP/HTTP
with JSON to the call an `[observe] otlp_traces` setting names, on a thread of its own that never
holds a request, and counts what it sent, what failed and what it dropped in
`spindle_trace_exports_total`. No crate is added. `story:trace-crosses-processes` follows in a
later wave and takes export from `run --component`.

Integration branch `wave/61`, forked from `wave/60` at its close (pull request 163 open), so the
unit builds on the request spans; `main` is merged in after release 0.54.0. A release follows this
wave.

## Selection

- `story:otlp-trace-export` (U1)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:otlp-trace-export` | `crates/spindle-cli` (a new `otlp.rs`, `environment.rs`, `calls.rs`, `serve.rs`, `main.rs`, the cases and an OTLP/JSON example fixture), `crates/spindle-ingress` (`observe.rs`, `surface.rs`, `observe/metrics.rs`), `ess/domains/observe.yaml` and its generated trees, `docs/design/observe.md`, `website/docs`, `README.md`, `AGENTS.md`, `CHANGELOG.md` |

One unit, in its own worktree from `wave/61`.
