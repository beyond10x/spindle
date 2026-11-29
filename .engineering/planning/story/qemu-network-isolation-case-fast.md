---
format: aep.planning-md/3
id: story:qemu-network-isolation-case-fast
kind: story
status: implemented
title: The QEMU network-isolation test ends without waiting out the guest's retries
relations:
- serves: vision:spindle
- depends_on: story:qemu-console-helper-built-once
scope:
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary.rs
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T07:00:15Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "proposed", to: "active", at: "2026-11-29T07:00:15Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":5}}}
- {from: "active", to: "implemented", at: "2026-11-29T08:26:26Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":6}}}
---
## Outcome

The QEMU test `no_process_outside_the_launcher_receives_the_vm_network` takes under 15 s, counted
from the test's start (the time nextest reports, the guest's boot included; a QEMU guest boots in
about 3.2 s, wave 40 U3's runs). It no longer waits out the guest's whole `call --within 30` retry
window, and it still fails when a process outside the launcher receives the VM network.

## Why

Found by wave 40's U2 implementor. The test takes about 34 s in each VM run (wave 40 U3's 20 runs:
33.8 s, the slowest QEMU case). The guest runs `/bin/spindle-qemu-probe call 10.77.0.9:7000 secret
--within 30` (`crates/spindle-qemu/tests/spindle-qemu/adversary.rs:490`). Nothing may answer, so
`call` retries `connect_timeout` of 1 s every 200 ms for the full 30 s (`probe.rs` `call`
`:145-156`). The sniffer loop (`adversary.rs:499`, up to 40 s) ends only when the VM exits. The
test is under the 60 s kill, but it holds more than half of it.

## Decided when planned

- The guest calls with `--within 3`. Each try of `call` sends frames onto the VM network, so 3 s
  of tries give the sniffer the same kind of frames it would have seen in 30 s.
- The sniffer loop's bound goes from 40 s to the VM's exit or 15 s, whichever is first.
- `call` itself does not change.

## Acceptance

All of it can be shown on a host with `/dev/kvm` and QEMU and without Firecracker.

- In 5 VM runs (`cargo nextest run -p spindle-qemu --run-ignored all -E
  'test(=adversary::no_process_outside_the_launcher_receives_the_vm_network)'` under `slot
  --here`), the test passes each time in under 15 s as nextest reports it (from the test's start,
  the guest's boot included), and the five times are reported.
- A mutant that lets a socket outside the launcher receive the VM network makes the test fail. An
  example is the launcher's network group joined on loopback without its namespace. The mutant is
  shown red once, then reverted, and its diff and output are reported.

## Scope

Derived 2026-11-29 by `story-scoper` at 9d9bfe85d. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Files:** `crates/spindle-qemu/tests/spindle-qemu/adversary.rs:439-518`
  (`no_process_outside_the_launcher_receives_the_vm_network`, the guest command `:490`, the 40 s
  sniff loop `:499`) — cited
- **Also likely:** `crates/spindle-qemu/src/bin/probe.rs` `call` `:145-156`, read only — inferred
- **Would collide with:** `story:qemu-console-helper-built-once` and
  `story:vm-tests-under-the-runner-budget` (`adversary.rs`); all three are one unit

## Delivered

Wave 41, unit U1 (second of three stories on one branch), merged into wave/41 at cc081723c (unit c3db21a1f, adversary a778b8502).

Changed from the plan, during the wave:

- The guest calls with `--within 3`. The case took 33.9 s before and 6.2 s after, 5 runs of 5.
- With QEMU started outside the launcher's namespace, the case went red in 2.8 s. The adversary showed that detection uses frames sent while the guest boots, so the `--within` length does not decide it.
