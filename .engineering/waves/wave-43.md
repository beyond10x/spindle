# Wave 43

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. The story serves vision:spindle.

Integration branch `wave/43`, forked from `wave/42` after its last unit (`story:firecracker-vm-cases-measured`) merges, so both `[Unreleased]` `### Added` lines of `CHANGELOG.md` are in order. The scoping pass read e92cf1e8c
(`wave/42` with `story:view-read-families` merged); every line number in the story is read there.
Release 0.37.0 follows this wave: it changes the product.

## Selection

No story under an agreed epic is open: `epic:observe` and `epic:runtime-observability` have every
decomposed story implemented, and `epic:runtime-observability-depth` is still draft. As in waves 38
to 42, the coordinator picked the wave under the standing rule: test-budget and test-coverage gaps
first, then the next step of the observability chain.

- No test-budget or test-coverage story is open after wave 42.
- `story:control-process-metrics` (U1): the next step of `epic:runtime-observability-depth`. Wave
  42 revised its body (D1-D7) and ordered it after `story:view-read-families`, which edited the
  same `counted`, `KEPT_LABELS` and `MetricLabel` lines. This wave adds D8-D11 and an acceptance
  case for D5 and for the frame-fed writer.

Left out:

- `story:telemetry-frame-capacity`: its design is open (wave 41).
- `story:binding-external-timer-durations`: it adds a sending instant to `Envelope`, a wire change.
- `story:egress-tests-steady-under-load`: stale, as wave 40 found.
- `story:queue-families`: it depends on `story:binding-external-timer-durations`, and it edits
  `metrics.rs`, which U1 edits.
- `story:telemetry-binding-per-vm-instance`: it edits `Supervisor::frame` in
  `crates/spindle-control/src/control.rs`, which U1 edits.

The story was scoped by one scoping pass. Its `## Scope` holds its surface.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:control-process-metrics` | `crates/spindle-control/src/server.rs` (`handle` `:225-277`), `crates/spindle-control/src/hub.rs`, `crates/spindle-control/src/control.rs` (`:216-224`, `:612-637`), `crates/spindle-ingress/src/observe/metrics.rs` (`counted` `:747-829`, a public writer), `crates/spindle-ingress/src/lib.rs:101`, `ess/domains/observe.yaml` (`MetricLabel` `:579-600`, `MetricFamilies` `:548-553`), the generated observe projections, the control tests, the observe docs, `CHANGELOG.md` |

One unit. No unit of wave 43 runs beside it. Wave 42's `story:firecracker-vm-cases-measured` also adds a line under `[Unreleased]` `### Added` of `CHANGELOG.md`; wave/43 forks after it merges, and U1's line goes after that line.

## Added during the wave

U2, `story:qemu-pair-reply-acknowledged`, was added on 2026-11-29 on the operator's order after
the QEMU pair case `microvm::two_qemu_instances_reach_each_other_over_tcp` failed on the release
pull request of 0.36.0, its second intermittent failure after wave 40's
`story:qemu-tcp-test-intermittent`. It is fixed in test code or quarantined in the test, never in a
product crate. It shares only `CHANGELOG.md` with U1 (U1 under `### Added`, U2 under `### Fixed`).
Wave 44's `story:control-binds-instance-listeners` also ends `### Fixed`; wave/44 forked before
U2, so when wave/44 merges main its line goes after U2's.

U3, `story:concurrent-reads-deadline-case-steady`, was added on 2026-11-29 on the operator's order
after `adversary_concurrent_reads::the_blocks_stop_at_their_deadline` failed main's macOS job on the
merge of release 0.36.0 and held its release: the day's second timing failure. It is fixed in its
test file only. It shares only `CHANGELOG.md` `### Fixed` with U2; U3's line goes after U2's.
