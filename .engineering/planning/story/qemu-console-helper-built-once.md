---
format: aep.planning-md/3
id: story:qemu-console-helper-built-once
kind: story
status: implemented
title: The QEMU console-byte test reads a helper built once
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-qemu/src/bin/probe.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/probe.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T07:00:14Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "proposed", to: "active", at: "2026-11-29T07:00:15Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "active", to: "implemented", at: "2026-11-29T08:26:26Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":6}}}
---
## Outcome

The QEMU test `a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report` no longer compiles a
guest helper with `rustc` in its body. The guest prints its byte that is not UTF-8 through a
subcommand of `spindle-qemu-probe`, which `task vm:guest-binaries` already builds once for every
VM test.

## Why

Found by wave 40's plan critics (scope, round 2). `crates/spindle-qemu/tests/spindle-qemu/adversary.rs`
`:249-285` writes a Rust source file and runs `rustc --target x86_64-unknown-linux-musl` on it
(`Command::new(&rustc)` `:265-280`). That is an expensive step inside a test, which the test budget
rules forbid. It also keeps a toolchain dependency in a test that the other VM tests lost in wave 40
(`story:vm-guest-binaries-built-by-check-vm`).

## Decided when planned

- The helper is a subcommand `rawbyte` of `spindle-qemu-probe` (`crates/spindle-qemu/src/bin/probe.rs`,
  enum `Probe` `:24-57`). It writes `guest log: caf\xe9\n` to stdout and exits 0. A new `[[bin]]`
  would change `crates/spindle-qemu/Cargo.toml`, `StaticBinaries` and `vm:guest-binaries`; a
  subcommand changes none of them.
- The test boots `probe_image` (`adversary.rs:122-130`) with the command `/bin/spindle-qemu-probe
  rawbyte`, and its assertions do not change.

## Acceptance

All of it can be shown on a host with `/dev/kvm` and QEMU and without Firecracker.

- `git grep -n -E 'Command::new\(&rustc\)|"rustc"' crates/spindle-qemu/tests` finds nothing.
- `spindle-qemu-probe rawbyte`, run on the host from `CARGO_BIN_EXE_spindle-qemu-probe` in a
  host-only case of `crates/spindle-qemu/tests/spindle-qemu/probe.rs` (not ignored, no VM), writes
  exactly the bytes `guest log: caf\xe9\n` and exits 0.
- `a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report` passes on such a host after
  `task vm:guest-binaries`, run through `cargo nextest run` under `slot --here`. Its time before
  and after is reported.
- `CHANGELOG.md` names the change under `### Fixed`.

## Scope

Derived 2026-11-29 by `story-scoper` at 9d9bfe85d. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Files:** `crates/spindle-qemu/tests/spindle-qemu/adversary.rs:249-285`
  (`a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report`, `Command::new(&rustc)`
  `:265-280`, `GUEST_TARGET` imported `:16`) — cited
- **Files:** `crates/spindle-qemu/src/bin/probe.rs` (enum `Probe` `:24-57`, `main` `:59`) — cited
- **Files:** `crates/spindle-qemu/tests/spindle-qemu/probe.rs`, the host-only probe cases — cited
- **Documents:** `CHANGELOG.md` — inferred
- **Would collide with:** `story:qemu-network-isolation-case-fast` and
  `story:vm-tests-under-the-runner-budget` (`adversary.rs`, `probe.rs`); all three are one unit

## Delivered

Wave 41, unit U1 (first of three stories on one branch), merged into wave/41 at cc081723c (unit 4941f96ab, round 2 09ec1602b, adversary a778b8502).

Changed from the plan, during the wave:

- The helper is a `rawbyte` subcommand of `spindle-qemu-probe`, built with the guest binaries. The case took 3.0 s before and after.
- The case is not ignored, so it needs a current probe. When the guest's probe is older than the tree, it fails naming the probe's path and `task vm:guest-binaries` (adversary note, round 2).
