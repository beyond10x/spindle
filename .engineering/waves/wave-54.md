# Wave 54

**In progress.** Planned by the coordinator on 2026-11-30. One feature story of `epic:split-run`
and two stories of `epic:kpi-ratchet`: U1 is a budget defect of the Gate's workspace test step,
which measured 100.2 s against its band edge of 106.8 s and its budget of 120 s on 33363af34; U2
refuses a measurement directory with no figure of its job; U3 delivers the events a component
committed before a crash after its restart.

Integration branch `wave/54`, forked from `wave/53` at 33363af34 (pull request 149, wave 53, not
yet merged); `main` is merged in after it lands. Release 0.48.0 follows this wave.

`story:front-ingress` waits for the owner's acceptance and its caller decision; it joins a later
wave. `story:spec-inputs-through-symlinks` waits for the ESS loader to accept links that resolve
inside the specification directory.

## Selection

- `story:test-step-headroom` (U1)
- `story:kpi-take-refuses-an-empty-measurement` (U2)
- `story:committed-events-survive-restart` (U3)

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:test-step-headroom` | the waits of 15 tests moved into settings of the types that own them (`crates/spindle-ingress` `Limits`, `crates/spindle-host/src/host/component.rs` settle and write bounds, `Linking` and its `main.rs` literals, `crates/spindle-capability` `HttpCall`, `crates/spindle-cli/src/egress.rs`), the conformance product built once per run under `target/` behind a file lock, the cases, `kpi/baseline/test.json` and `ess/kpi/test.json` (seeded on the integration commit), `AGENTS.md`, `CHANGELOG.md` |
| U2 | `story:kpi-take-refuses-an-empty-measurement` | `crates/spindle-kpi` (`take`, `check`, the refusal, its cases, one adversary case of wave 53), `Taskfile.yml` task descriptions, `AGENTS.md` (the `spindle-kpi` row and the release take procedures), `CHANGELOG.md` |
| U3 | `story:committed-events-survive-restart` | `crates/spindle-host` (the delivery cursor, the replay on start), `crates/spindle-channel` (`Sender::restage`), `crates/spindle-cli` (`--state` with `--component`, PostgreSQL settings, `Linking`), `crates/spindle-store`, the split-restart cases, two PostgreSQL cases, `website/docs`, `AGENTS.md`, `CHANGELOG.md` |

The three units run in parallel, each in its own worktree from `wave/54`. Merge order: U1, then
U2, then U3; U3 rebases onto `wave/54` after U1 is merged and before its adversary round (shared:
`host/component.rs`, `Linking` and its `main.rs` literals, `run_component.rs`). U1's 20 Gate
attempts and its seed of `test.workspace.step_ms` run on the integration commit with all three
units merged.
