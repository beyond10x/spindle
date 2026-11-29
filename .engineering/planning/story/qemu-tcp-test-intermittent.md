---
format: aep.planning-md/3
id: story:qemu-tcp-test-intermittent
kind: story
status: implemented
title: Two QEMU instances reach each other over TCP every time
relations:
- serves: vision:spindle
- depends_on: story:vm-guest-binaries-built-by-check-vm
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: inferred
  path: crates/spindle-qemu/src/bin/init/guest.rs
- confidence: inferred
  path: crates/spindle-qemu/src/bin/probe.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs
- confidence: inferred
  path: crates/spindle-qemu/tests/spindle-qemu/main.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/microvm.rs
- confidence: inferred
  path: crates/spindle-qemu/tests/spindle-qemu/probe.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T04:50:15Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "proposed", to: "active", at: "2026-11-29T04:50:15Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":9}}}
- {from: "active", to: "implemented", at: "2026-11-29T07:29:39Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":2,"review_outcome":10}}}
---
## Outcome

`microvm::two_qemu_instances_reach_each_other_over_tcp` passes on every run of `task check:vm`,
or its failure names the cause. The serving probe ends once its reply is sent and no longer waits
for the caller to close the connection. Every assertion of the test prints both consoles, both
`qemu.log` files and the time each microVM took to boot and to exit. The test waits for both
microVMs under one shared deadline below 60 s.

## Origin

Wave 11 gate, 2026-11-06: one failure in six runs, then three passes alone, one in the whole binary
at four threads and one at one thread. The failing assertion is `microvm.rs:295`,
`assert_eq!(west_exit, OK, ...)`: the serving microVM did not exit OK. The file is unchanged since
a86f229cd, so line 295 checked the server then too. The gate log kept the panic line but not the
consoles, so the cause is not known.

Read from the code, not observed. After it writes its reply, `serve` waits for the caller to close
the connection (`read_to_end`, `crates/spindle-qemu/src/bin/probe.rs:100-105`). The caller exits
once it reads the reply, and its guest init powers the VM off (`init/guest.rs:53-58`). If the
caller's close is lost, nothing sends it again. The server's read then times out after `EXCHANGE`
(30 s, `probe.rs:11`) and the server exits 1, inside the 90 s `BOOT` bound. The thread count
cannot cross-wire guests: each launcher has its own namespace and network group (`lib.rs:12-13`,
`namespace.rs:4-6`, `:156`).

## Acceptance

- `a_serving_probe_exits_once_its_reply_is_sent` (a new host-only module
  `crates/spindle-qemu/tests/spindle-qemu/probe.rs`, not ignored, no VM): the test starts
  `CARGO_BIN_EXE_spindle-qemu-probe serve 127.0.0.1:<port>`, connects, sends a line, reads the
  reply and keeps the connection open. The probe exits 0 within 5 s. It fails before the change:
  the probe still runs at 5 s (it would block 30 s and exit 1), and the test kills it. It runs
  under 6 s. It uses the loopback interface only.
- In `two_qemu_instances_reach_each_other_over_tcp` (`microvm.rs:245-306`), each assertion
  (`:295`, `:297`, `:303`) prints both consoles, both `qemu.log` files, and the time from launch
  to the first `spindle-init: eth0` console line (boot) and from launch to the return of `wait`
  (exit), for each microVM.
- The test waits for both microVMs under one deadline of at most 50 s, replacing the two waits of
  `BOOT` (90 s each, `microvm.rs:21`, `finished` `:158-171`).
- The probe's other callers keep passing: `adversary.rs:342`, `:384` and `:494`.
- Measurement, not a test, on this unit's head, cut from `wave/40` with U2 in (D5): a script
  without the `slot` prefix runs `task check:vm` 20 times in a row, each run building the guest
  binaries the way U2's step does; cargo inside goes through the shim. The bar is 20 of 20 runs
  passed. The report gives the pass count and the slowest boot and exit times. A failed run is
  reported with its consoles, and the unit is not green below 20 of 20.

## Decided when scoped

The coordinator took each option on 2026-11-29; D1 was answered and D5 and D6 added after critic
round 1.

- D1 A: `serve` sets `SO_LINGER` on the accepted connection and closes it after the reply, without
  `read_to_end` (`libc` is already a dependency, `crates/spindle-qemu/Cargo.toml:21`). The comment
  at `probe.rs:100-102` kept `read_to_end` so that the probe would not exit, and the guest would
  not power off, before the reply reached the caller. A linger of a few seconds keeps that: the
  close does not return until the reply and the close are acknowledged, or the linger ends. What
  it drops is the wait for the caller's own close, which nothing sends again once the caller's
  guest has powered off, and which is the likely cause of the failure.
- D2 A: no `tcdrain` before power-off in guest init. It is added only if the 20-run measurement
  shows a lost exit report (`Exit{None,None}`, `lib.rs:529-534`).
- D3 A: "boot" is the first `spindle-init: eth0` console line.
- D4 A: this story does not edit `prepare()` (`microvm.rs:42-66`) or `Taskfile.yml`. Both belong
  to U2 `story:vm-guest-binaries-built-by-check-vm`.
- D5 A: this story is built after U2 merges, its worktree cut from `wave/40` with U2 in. Its
  measurement boots the guest binaries that U2's step builds (release), not the debug guests the
  nested build makes today, and after U2 a plain `cargo test` could boot a probe built before this
  story's change.
- D6 A: the first draft asked that 20 runs pass. That bar stays: 20 of 20, measured through
  `task check:vm`.

## Scope

Derived 2026-11-29 by `story-scoper` at 96bde3947. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-qemu`, the VM test module and the guest probe — cited
- **Files:** `crates/spindle-qemu/tests/spindle-qemu/microvm.rs` (`two_qemu_instances_reach_each_other_over_tcp`
  `:245-306`, `BOOT` `:21`, `finished` `:158-171`, `console` `:145`) — cited
- **Files:** `crates/spindle-qemu/src/bin/probe.rs` (`serve` `:82-108`, `call` `:110-132`,
  `EXCHANGE` `:11`) — inferred, the fix site
- **Files:** a new module `crates/spindle-qemu/tests/spindle-qemu/probe.rs` and its `mod` line in
  `crates/spindle-qemu/tests/spindle-qemu/main.rs` — inferred
- **Also likely:** `crates/spindle-qemu/src/bin/init/guest.rs` (`main` `:53-58`, `power_off`
  `:347-356`), only under D2 — inferred
- **Documents:** none
- **Would collide with:** U2 `story:vm-guest-binaries-built-by-check-vm` in `microvm.rs`: U2 edits
  `prepare()` (`:42-66`) only, this story the tcp test body (`:245-306`).
- **Safety fact:** each `QemuLauncher` owns its user and network namespace and its multicast group
  (`lib.rs:12-13`, `namespace.rs:4-6`, `:156`), so parallel tests cannot cross-wire guests.
  Unproven.
- Not established: how long the microVMs take to boot under the gate's load, so whether 50 s fits
  is measured by the 20 runs.

## Delivered

Wave 40, unit U3, merged into wave/40 at 0c1b7ca55 (unit 7df77f194, round 2 85c4f3257, adversary 1824c3b19). Adversary round 1 found one red case: when the 5 s `SO_LINGER` ran out with the reply unacknowledged, `serve` still exited 0 and printed `served`. Round 2 fixed it and carried the adversary's second case, which kills the no-linger mutant that the unit's own host case missed.

Changed from the plan, during the wave:

- `SO_LINGER` is gone. After its reply, `serve` shuts down its write side and polls `SIOCOUTQ` for up to 5 s. If bytes are still unacknowledged, it exits 1 and names the peer and the count. The check is Linux-only: elsewhere `serve` fails saying so, and the probe tests are gated on Linux.
- East calls with `--within 40`, inside the pair's 50 s deadline, so east's own connect error reaches its console.
- Measurement deviation: `task check:vm` cannot pass on this host, which has no Firecracker binary. The 20 runs were `cargo nextest run -p spindle-qemu --run-ignored all` under `slot --here`: 20 of 20 passed (37 cases, 33.8-33.9 s each). The tcp pair took 3.0-4.3 s.
- `CHANGELOG.md` was outside the planned scope and was added.
