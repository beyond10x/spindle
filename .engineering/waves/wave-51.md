# Wave 51

**In progress.** Planned by the coordinator on 2026-11-30. U1 removes a `501` that ESS's
interpreter 0.99.22 refuses as unsupported: a view filter comparing with an `Optional` parameter
the read leaves out. U2 is the next lane story of `epic:kpi-ratchet`: the test count, the skipped
count and the test steps' times held by `kpi/baseline/test.json`. Both are checked against the code
at c9fd6c7ba (`wave/50` before its close).

Integration branch `wave/51`, forked from the close commit of `wave/50`; `main` is merged in once
wave 50 lands. Release 0.45.0 follows this wave.

## Selection

- `story:view-filter-on-an-omitted-parameter` (U1)
- `story:kpi-test-figures` (U2)

Left out: `story:kpi-build-figures` and `story:kpi-docs-figures` depend on `story:kpi-test-figures`,
and `story:kpi-ci-job-figures` on both, so none of them can share its wave. They carry their
reviewed bodies and stay draft: build and docs form wave 52, ci-job wave 53.

`story:commands-as-fast-as-0-25` is withdrawn at the close of wave 50: its reporter withdrew the
figure, and its runtime cost is held by `story:kpi-runtime-figures` from 0.44.0.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:view-filter-on-an-omitted-parameter` | `crates/spindle-host/src/view.rs` (`holds`, `truth`, a new `Read` method beside `unguarded_optional_fields`, the detail writer beside `guard`), `crates/spindle-host/src/host.rs` (`held`), the doc in `crates/spindle-ingress/src/answer.rs`, a new row in `crates/spindle-docs/src/status.rs` and the generated `website/docs/status.md` and `website/data/status.json`, the fixture `crates/spindle-host/tests/fixtures/omitted-parameter/`, a new host test module `omitted_parameter.rs`, one case in the host's `postgres.rs`, one ingress case in `view_parameters.rs`, `CHANGELOG.md` |
| U2 | `story:kpi-test-figures` | `scripts/within.sh`, `Taskfile.yml` (`check:the_tests_pass_within_the_budget`, `check:postgres:run`), the `measure` subcommands of `crates/spindle-kpi`, `kpi/baseline/test.json` (new), `ess/kpi/test.json` (the bands), lines 56-58 of `scripts/kpi-catalogue.adversary-test.sh`, `CHANGELOG.md` |

The two units run side by side. Shared files:

- `CHANGELOG.md`: each unit adds one line (U1 under Fixed, U2 under Added).
- `kpi/baseline/test.json`: U2 creates it with the exact test count. U1 adds tests, so U1 merges
  first and U2 takes the count after U1 is on `wave/51`, as its D3 says.
- `kpi/baseline/runtime.json`: U1 takes a runtime figure it improves; U2 does not touch the file.

Merge order: U1, U2. The coordinator resolves the CHANGELOG at each merge, regenerates the pages on
`wave/51` after the last merge, and runs `task docs-check` there.
