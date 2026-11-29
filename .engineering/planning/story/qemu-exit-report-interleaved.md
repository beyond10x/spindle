---
format: aep.planning-md/3
id: story:qemu-exit-report-interleaved
kind: story
status: draft
title: The QEMU launcher reads the guest's exit when a kernel message interleaves with it
relations:
- serves: vision:spindle
revision: 1
---
# The QEMU launcher reads the guest's exit when a kernel message interleaves with it

## Outcome

`spindle_qemu::reported_exit` (`crates/spindle-qemu/src/lib.rs:586`) reads the exit the guest init
reported even when the guest kernel writes a message onto the console between init's
`spindle-init: exit code=<n>` and its line end. A case feeds it
`spindle-init: exit code=0[    6.041287] net eth0: Unexpected TXQ (0) queue failure: -5\n` and gets
`code 0`; a report whose value is not a number still gives none.

## Why

PR 129 (wave 43), CI run 46268194077, job `Firecracker VM`:
`microvm::an_instance_started_through_the_target_contract_gets_the_ceiling` failed with
`left: Exit { code: None, signal: None }`, `right: Exit { code: Some(0), signal: None }`. The
console held `spindle-init: exit code=0[    6.041287] net eth0: Unexpected TXQ (0) queue
failure: -5` and then `reboot: Power down`: the guest ended as it should, and the launcher could
not parse `0[    6.041287] net eth0: …` as a number, so a guest that exited 0 reads as one that
reported nothing. `reported_exit` splits the report at the first newline and parses the whole
remainder. The race is between init's `writeln!` and a kernel `printk` on `ttyS0`; nothing in the
wave 43 diff touches it. Filed by the coordinator on 2026-11-29.

## Open

- Whether the parse takes the leading digits (and sign) of the value, or init writes its report
  with one `write` call ending in `\n` and the launcher matches `\r?\n` and the kernel's `[` prefix.
- Whether `crates/spindle-firecracker` reads the exit the same way.
