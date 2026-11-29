---
format: aep.planning-md/3
id: story:qemu-console-helper-built-once
kind: story
status: draft
title: The QEMU console-byte test reads a helper built once
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

The QEMU test `a_console_byte_that_is_not_utf8_does_not_lose_the_exit_report` no longer compiles
its guest helper with `rustc` inside the test. The helper is built once, by the step that builds
the guest binaries (`task vm:guest-binaries`), and the test reads it from
`SPINDLE_GUEST_BIN_DIR`.

## Why

Found by wave 40's plan critics (scope, round 2). `crates/spindle-qemu/tests/spindle-qemu/adversary.rs`
`:249-285` writes a Rust source file and runs `rustc --target x86_64-unknown-linux-musl` on it in
the test body. This is the expensive-step-per-test shape that the test budget rules forbid. It
also gives the test a toolchain dependency that the other VM tests lost in wave 40
(`story:vm-guest-binaries-built-by-check-vm`).

## Acceptance

- `git grep -n 'Command::new(&rustc)' crates/spindle-qemu/tests` finds nothing.
- `task vm:guest-binaries` builds the helper with the four guest binaries. A missing helper makes
  the test fail with its path and `task check:vm` in the message, like the other guest binaries.
- The test passes on a host with `/dev/kvm`, and its time is reported before and after.
