# Wave 38

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. All stories serve vision:spindle.

Integration branch `wave/38`, forked from `main` at 67d78cd3 (wave 37, PR 118). The scopers read
98e8cdc2, which differs from 67d78cd3 only in wave 37's merge commit; every line number in the
stories is read there. Release 0.32.0 follows this wave: it changes the product.

## Selection

No accepted story was left in the backlog: wave 36 delivered the last one and wave 37 a test-budget
fix. The coordinator took two drafts:

- `story:refused-bound-marks-an-unknown-commit` (U1): a correctness follow-up of wave 35. A request
  record lists a bound command whose commit the store reported unknown under `refused_bound` and
  says nothing it would have written was written; found by wave 35's adversary (round 2 of
  `story:unknown-commit-in-seed-and-retries`).
- `story:metric-families-route` (U2): the next step of the observability chain wave 35 started
  (`epic:runtime-observability-depth`, still draft). It depends only on
  `story:observe-label-vocabulary`, delivered in 0.30.0; the type and schema it answers with exist.

Each story was scoped by one `story-scoper`. Each story's `## Scope` holds its surface and its
`## Decided when scoped` the options taken (every default A).

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:refused-bound-marks-an-unknown-commit` | `crates/spindle-ingress/src/observe.rs` (the request record, about lines 350-441), `ess/domains/observe.yaml` and its generated projections (`ess/generated/jsonschema`, `crates/spindle-observe-api`, `ui/src/api/generated`), `ui/src/api/shapes.ts`, a requests fixture, `unknown_commit.rs`, `docs/design/spindle.md`, `website/docs/concepts/observe.md`, `README.md`, `CHANGELOG.md` |
| U2 | `story:metric-families-route` | `crates/spindle-ingress/src/observe.rs` (`Reserved`, about lines 82-127, and `reserved`, about 1265-1322), `observe/metrics.rs`, spindle-cli tests `observe.rs`, `docs/design/observe.md`, `README.md`, `crates/spindle-cli/src/cli.rs` and `website/docs/reference/cli.md` if the `--observe` help changes, `CHANGELOG.md` |

The two are built in parallel. They share `crates/spindle-ingress/src/observe.rs`, in different
parts of the file, and `README.md` and `CHANGELOG.md`, appends. U2 leaves `ess/domains/observe.yaml`
and the generated files to U1 (its D6). Merge order U1, U2; the later merge keeps both sides. U1
regenerates the observe projections; U2 regenerates `website/docs/reference/cli.md` if its help
changes.
