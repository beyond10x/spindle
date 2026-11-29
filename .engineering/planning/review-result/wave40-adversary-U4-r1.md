---
format: aep.planning-md/3
id: review-result:wave40-adversary-U4-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 40 U4
relations:
- reviews: story:kernel-single-backend-features-build
revision: 1
---
unit: wave 40 U4 story:kernel-single-backend-features-build, unit head 25813e58f (adversary cases at 3c9678f35 on adv/w40-u4)
verdict: nothing found
cases: executed 557→557, red 0
origin: introduced 0 / pre-existing 0 / undecided 0
wrote-outside-worktree: 15 paths, all in the assigned scratch directory (part 6)
needs-coordinator: none

## 1. Diff

`git --no-pager diff --stat 25813e58f HEAD`:

```
 scripts/adversary_w40_u4.sh | 76 +++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 76 insertions(+)
```

One check-script file. Not an implementation file. It runs only when called by name; no gate calls it.

## 2. Cases added

`scripts/adversary_w40_u4.sh`, POSIX sh. Run with `slot --timeout 30m sh scripts/adversary_w40_u4.sh <case>`. Each case was run alone, in the order shown. All passed (green) the first time they ran:

| case | command | what it covers | result (time) |
|---|---|---|---|
| none | `cargo clippy -p spindle-kernel --no-default-features --all-targets -- -D warnings` | the kernel with no backend, tests included | ok, 1m04s |
| host | `cargo clippy -p spindle-host --no-default-features --all-targets -- -D warnings` | the host without `sqlite` | ok, 57s |
| dependents | `cargo clippy -p spindle-channel -p spindle-store-browser -p spindle-telemetry --all-targets -- -D warnings` | the crates that take the kernel with `default-features = false`, linted alone: kernel with no backend on the host target | ok, 54s |
| test-postgres | `cargo nextest run -p spindle-kernel --no-default-features --features postgres` | runs the tests with postgres alone, beyond building them | 315 run, 315 passed, 58 skipped; build 2m39s, run 3.5s |
| test-sqlite | `cargo nextest run -p spindle-kernel --no-default-features --features sqlite` | the same with sqlite alone | 541 run, 541 passed, 1 skipped; build 2m22s, run 5.8s |

There is no red output to quote. `cargo tree -e features -i spindle-kernel -p spindle-host --no-default-features` shows that the host's dev-dependency selects the kernel's `default` features. So no workspace crate selects `postgres` alone, which confirms the story's "Safety fact".

## 3. Suite run (after the cases existed)

- `slot --timeout 30m task check:the_kernel_builds_on_one_backend`: exit 0.
  - First run on the build node: 06:10:59 to 06:12:31, about 92 s (postgres 47.2 s, sqlite 39.9 s). Dependencies were partly warm from the case runs.
  - Second run: 06:12:31 to 06:12:35, about 4 s (0.13 s and 0.12 s).
- `cargo nextest list -p spindle-kernel --locked --message-format oneline` (default features): exit 0. It lists 557 tests: 23 lib and 534 in `spindle-kernel::spindle-kernel`. That matches the implementor's 557.
- The base count was not built. Every attribute the diff adds is `cfg(feature = "sqlite")`, `cfg(feature = "postgres")` or `cfg(all(feature = "postgres", feature = "sqlite"))`, and each is true under the default features (`Cargo.toml:12`). So the default test list cannot shrink.

## 4. Judgement findings

None.

## 5. Attacked, could not break

- Other feature sets: the kernel with no backend, the dependents linted alone and the host without sqlite all lint clean (cases none, host, dependents).
- Tests at runtime with one backend: both pass (test-postgres, test-sqlite).
- Tests dropped from the default run: none. 557 listed, and the gate predicates are all true by default.
- Place in `task check`: after `cargo clippy --workspace` (`Taskfile.yml:38`) and before `check:the_tests_pass_within_the_budget`, as the acceptance says. The step sets no RUSTFLAGS and no `CARGO_*` variable.
- CI: `.github/workflows/ci.yml:131` runs `task check`, so the forge runs the step.
- Cost: about 92 s on first build, about 4 s warm, within the pool limit. The single-backend feature sets build separate artifacts, so they do not invalidate the workspace's clippy cache.
- The red run is not reproduced. Gating `FEED_PAGE` would mean mutating `src/sqlite.rs`, and a copy would need a cold build. By reading: `groups_after` (`sqlite.rs:1960`) is not gated, so with postgres alone the name would not resolve.
- Doctests: the kernel has none, so `--all-targets` leaves nothing unchecked.
- CHANGELOG (`CHANGELOG.md:9-14`): every claim matches what was measured. The library and tests build without a warning on each backend alone, `FEED_PAGE` was the constant, and the step name is correct.
- `adversary_postgres_scan.rs`: `SIZES` and `sqlite_noise` are used only by the SQLite test. The postgres tests use `POSTGRES_SIZES` (`:203`).

## 6. Paths written outside the worktree

All in `<local path>`:
case-none.log, case-host.log, case-dependents.log, case-test-postgres.log, case-test-sqlite.log, none.start, host.start, dependents.start, test-postgres.start, test-sqlite.start, step-cold.log, step-warm.log, list-default.log, commit-msg.txt.
Plus this report: `<local path>`.
Builds ran on the build node through slot. There is no `target/` in the worktree.

## 7. Findings

```findings
[]
```
