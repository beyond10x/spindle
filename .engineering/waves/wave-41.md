# Wave 41

**In progress.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first) and the operator's order that spindle keeps
being developed. All stories serve vision:spindle.

Integration branch `wave/41`, forked from `main` after wave 40 (PR 123) merges. The scopers read
9d9bfe85d (wave 40's head before its close commit); every line number in the stories is read
there. Release 0.35.0 follows this wave: it changes the product.

## Selection

No story under an agreed epic is open: `epic:observe` and `epic:runtime-observability` have every
decomposed story implemented, and `epic:runtime-observability-depth` is still draft. As in waves 38
to 40, the coordinator picked the wave under the standing rule: test-budget fixes first, then the
next steps of the observability chain.

- `story:qemu-console-helper-built-once`, `story:qemu-network-isolation-case-fast` and
  `story:vm-tests-under-the-runner-budget` (U1, one unit, in that order): test-budget fixes. The
  first two were filed at wave 40's close. A QEMU test compiles a guest helper with `rustc` in its
  body, and the network-isolation case waits out the guest's 30 s of retries (about 34 s a run).
  `check:vm` runs `cargo test`, which kills no test, and several VM waits are 90 s or 180 s.
- `story:admission-durations` (U2): the next step of `epic:runtime-observability-depth` after
  `story:request-histogram-operation-labels` (wave 40). Its two decisions are now resolved to lines
  in the tree.
Left out:

- `story:telemetry-frame-capacity`: proposed as U3 and dropped after plan critics round 1. The
  design planned for it, leaving out the histograms that hold no observation, shortens a typical
  frame but not the largest one, where every histogram holds an observation, so it does not stop
  that frame being dropped. A split over several samples needs a new `Sample` field and a change to
  every reader. The story stays a draft with the design open, and is `informed_by` the depth epic,
  which promises nothing about frame size.

- `story:view-read-families`: a rows histogram needs other buckets than durations, which changes
  what `sum_us` means on the wire (`ess/domains/observe.yaml` `Histogram` `:223-239`). That needs
  a decision first. It also edits the same lines of `metrics.rs` `FAMILIES`, `families.json` and
  `adversary_w35_u2.rs:76` as U2.
- `story:control-process-metrics`: it edits `metrics.rs` like U2. Kept for wave 42.
- `story:binding-external-timer-durations`: it adds a sending instant to `Envelope`, a wire change.
- `story:egress-tests-steady-under-load`: stale, as wave 40 found. The 10 s lane wait it names is
  gone.
- No story for the workspace test step. Wave 39's gate ran `cargo nextest run --workspace` in
  118.0 s of 120 s; wave 40's gate ran it in 22.0 s of 120 s (2366 tests). The 118 s was the
  build node's load (eight other checks), not the tests.

Each story was scoped by one `story-scoper`. Each story's `## Scope` holds its surface.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:qemu-console-helper-built-once`, then `story:qemu-network-isolation-case-fast`, then `story:vm-tests-under-the-runner-budget` | `Taskfile.yml` (`vm:guest-binaries` `:241-244`, `check:vm` `:246-250`), `crates/spindle-qemu/src/bin/probe.rs` (a `rawbyte` subcommand, `call` `:145-156`), `crates/spindle-qemu/tests` (`spindle-qemu/adversary.rs`, `spindle-qemu/microvm.rs`, `spindle-qemu/rally.rs`, `support/rally.rs`), `crates/spindle-firecracker/tests/spindle-firecracker` (`firecracker.rs`, `adversary.rs`, `rally.rs`), `AGENTS.md` `:125-141`, `CHANGELOG.md` |
| U2 | `story:admission-durations` | `crates/spindle-host/src/admission.rs`, `crates/spindle-host/src/host.rs` (`:935`, `:1152-1201`, `:1818`), `crates/spindle-host/src/host/reader.rs` (`:34-46`, `:111`), `crates/spindle-ingress/src/observe/metrics.rs` (`FAMILIES` `:62`, `exposition` `:574-604`), `ess/fixtures/observe/metrics/families.json`, `ess/domains/observe.yaml` (`:560-561`, `:592`), the generated observe projections, `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:76`, `crates/spindle-cli/tests/spindle-cli/observe.rs`, `CHANGELOG.md` |
U2 also documents its family in `website/docs/concepts/observe.md` (`:52-67`) and
`docs/design/observe.md` (`:307`).

Both units start at once. The shared files:

- U1 shares no source file with U2, and no document but `CHANGELOG.md`.
- Both append to `CHANGELOG.md` under `[Unreleased]` (U1 under `### Fixed`, U2 under
  `### Added`); the later merge keeps both sides.
- Only U2 changes the `spindle.observe` model or its generated projections.

Merge order: U2, then U1. U2 regenerates the observe projections, which the gate's drift check
reads. U1 changes `check:vm`, which `task check` does not run, and its measurements run on a host
with `/dev/kvm` under `slot --here`; it merges last so that its long VM runs do not hold U2.
