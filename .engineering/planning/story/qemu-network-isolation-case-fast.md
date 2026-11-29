---
format: aep.planning-md/3
id: story:qemu-network-isolation-case-fast
kind: story
status: draft
title: The QEMU network-isolation test ends without waiting out the guest's retries
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

The QEMU test `no_process_outside_the_launcher_receives_the_vm_network` ends in under 10 s on an
idle host. It no longer waits out the guest's whole `call --within 30` retry window.

## Why

Found by wave 40's U2 implementor. In each VM run this test takes about 34 s
(`crates/spindle-qemu/tests/spindle-qemu/adversary.rs:439`). The guest runs
`/bin/spindle-qemu-probe call 10.77.0.9:7000 secret --within 30`, which retries for the full
30 s because nothing outside the launcher may answer. The test is under the 60 s kill, but it
uses more than half of it, and it holds the VM step's time.

## Acceptance

- The guest's call fails fast when the address is unreachable (for example, a short `--within`
  or a check that the connection was refused or got no route), and the test still fails when a
  process outside the launcher receives the VM network (shown once with a mutant, then reverted).
- In 5 VM runs under `slot --here`, the test takes under 10 s each time.
