# Wave 59

**In progress.** Planned by the coordinator on 2026-12-01. The first story of the tracing set of
`epic:runtime-observability-depth`, accepted by the operator first of the four: `spindle.observe`
declares the nouns a trace is made of (`Trace`, `Span`, their ids, levels, results and labels),
`RequestRecord` gains an optional `trace_id`, and a checked fixture holds one rally trace. No run
writes a trace yet; `story:request-span-tree`, `story:otlp-trace-export` and
`story:trace-crosses-processes` follow in later waves.

Integration branch `wave/59`, forked from `main` after wave 58. A release follows this wave.

## Selection

- `story:trace-nouns-specified` (U1)
- `story:loaded-runner-writer-verdict-flake` (U2)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:trace-nouns-specified` | `ess/domains/observe.yaml`, the generated trees (`ess/generated/jsonschema`, `crates/spindle-observe-api`, `ui/src/api/generated`), `ess/fixtures/observe/traces/`, `ess/fixtures/observe/requests/traced.json`, `Taskfile.yml`, `crates/spindle-cli/tests/spindle-cli` (`trace_nouns.rs`, `main.rs`), `ui/src/api` (`shapes.ts`, `types.ts`, `types.test.ts`), `docs/design/observe.md`, `AGENTS.md`, `CHANGELOG.md` |
| U2 | `story:loaded-runner-writer-verdict-flake` | `crates/spindle-host/tests/spindle-host` (`postgres.rs`, `adversary_concurrent_reads.rs`), `CHANGELOG.md` |

U2, a defect of the PostgreSQL lane that failed twice on CI runner load, joined the wave after U1 merged; it forks from `wave/59` at 3f2f1d45 and shares only `CHANGELOG.md` with U1.

Each unit in its own worktree from `wave/59`.
