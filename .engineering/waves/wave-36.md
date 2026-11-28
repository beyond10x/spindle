# Wave 36

**In progress.** Planned by the coordinator on 2026-11-28 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first). All stories serve vision:spindle.

Integration branch `wave/36`, forked from `main` at 9a6bb69c (release 0.30.0, PR 115). Every line
number in the stories is read there. Release 0.31.0 follows this wave.

## Selection

- `story:control-test-deadlines-under-the-kill` (U1): a test-budget fix. On 2026-11-28 the Gate of
  `main` (run 46163083185, attempt 1) went red when nextest killed
  `control::a_view_is_answered_through_the_instance_ingress` at 60.007 s with no message; the
  release of 0.28.0 waited on a rerun. The test file's own deadlines add up to as much as 220 s.
- `story:paused-leader-answer-steady` (U3): a test-budget fix. On 2026-11-28 the PostgreSQL lane of
  PR 115 (run 46190502065, attempt 1) failed when one test was answered `500` where it asserts
  `503`; the release of 0.30.0 waited on a rerun.
- `story:toolchain-install` (U2): a consumer's request, accepted by the host operator for this wave
  on 2026-11-28 (D-W36-toolchain A), with the requester's answers D1 and D2.

No epic is active with an accepted story left undelivered; wave 35 delivered the last planned one.

Each story was scoped by one `story-scoper` at the head of `release/0.30.0` (414edb8b), whose only
difference from 9a6bb69c is the release commit. Each story's `## Scope` holds its surface, its
`## Decided when scoped` the options taken, and U1's `## Measured when scoped` the CI measurement.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:control-test-deadlines-under-the-kill` | `crates/spindle-control/tests/spindle-control/`, the fixture binary; `free_address` and `CHANGELOG.md` only if the port race is the cause |
| U2 | `story:toolchain-install` | `crates/spindle-cli/src/{cli,main,toolchain}.rs`, its tests, `build.rs`, `Cargo.toml`, `Cargo.lock`, `spindle-docs`, generated docs, `README.md`, `AGENTS.md`, `CHANGELOG.md` |
| U3 | `story:paused-leader-answer-steady` | `crates/spindle-cli/tests/spindle-cli/adversary_w31_u6.rs`; maybe `crates/spindle-cli/src/database.rs` and `serve.rs`, and `CHANGELOG.md`; never `cli.rs` or `cli.md` |

The three are built in parallel. Checked with `aep plan artifact waves --status draft`, keeping only
the `collision:` lines whose two stories are both in this wave: the three share `CHANGELOG.md`
(inferred for each), an append under `## [Unreleased]`, and nothing else. U2 and U3 both touch
`crates/spindle-cli` but no common file: U3 leaves `cli.rs` and the generated `cli.md` to U2. Merge
order U1, U3, U2; each later merge keeps both sides of `CHANGELOG.md`. U3 started before activation,
on `unit/w36-paused-answer` forked from `main` at b45ba333 (wave 35); it merges into `wave/36` like
the others.

## Gate

- Local: `slot --timeout 30m task check` and `slot --timeout 30m --tokens 4 task check:postgres` on
  the merged `wave/36`; each test within 60 s, the test step within 120 s, the lane within 100 s
  and each lane test within 15 s.
- Each unit gets an adversary round before its merge.
- The wave PR is green on Gate, PostgreSQL, macOS and Build documentation.
