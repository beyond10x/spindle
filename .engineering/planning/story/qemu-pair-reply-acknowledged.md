---
format: aep.planning-md/3
id: story:qemu-pair-reply-acknowledged
kind: story
status: implemented
title: The QEMU pair case ends its exchange by end of stream, in test code only
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-qemu/src/bin/probe.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w43_u2.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/main.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/microvm.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/probe.rs
revision: 11
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T11:05:20Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T11:05:20Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-29T14:11:32Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
## Outcome

The QEMU case `microvm::two_qemu_instances_reach_each_other_over_tcp` does not fail because the
calling microVM powered off before its kernel acknowledged the serving probe's reply. The fix is in
test code only: `call` in `spindle-qemu-probe`, the guest test binary that only
`task vm:guest-binaries` builds and no release ships (`crates/spindle-qemu/src/bin/probe.rs`;
release.yml ships only `b10x-spindle`), and the spindle-qemu tests. No product crate changes.

## Why

On spindle#128 (run 46252269616, job `Firecracker VM` on `ubuntu-24.04`, attempt 1) the case failed
in 17.5 s with `west did not exit OK`. West's console:
`spindle-qemu-probe: 21 bytes of the reply to 10.77.0.3:47468 not acknowledged within 5s`, then
`spindle-init: exit code=1`. East had printed its reply and exited at 12.28 s. The same case passed
on spindle#127 (run 46250590712) and on this host. It is the second intermittent failure of this
case: wave 40's `story:qemu-tcp-test-intermittent` made `serve` end once its reply is acknowledged
(`SIOCOUTQ` reaches 0, at most `LINGER`, 5 s, `probe.rs:112-128`) instead of waiting for the
caller's close, because a close lost when the calling guest powers off is never sent again.

`call` (`probe.rs:155`) reads one line and exits, and its guest powers off when the probe exits. The
21 unacknowledged bytes are the 20-byte reply and `serve`'s end of stream: east's acknowledgement of
them did not reach west before east's VM powered off (inferred from the count, not measured).

## Decisions

- D1: `serve` is unchanged; wave 40's promise that the serving probe ends once its reply is
  acknowledged and does not wait for the caller's close stands, and its cases
  (`probe::a_serving_probe_exits_once_its_reply_is_sent`, the `adversary_w40_u3` cases) are not
  changed.
- D2: `call`, after it reads the reply line, reads until `serve`'s end of stream (a read returning
  0, within the existing 30 s `EXCHANGE` read timeout), shuts down its own write side, and keeps
  its socket open until its own end of stream is acknowledged (`SIOCOUTQ` reaches 0), at most
  `LINGER`. West acknowledging east's end of stream means west received it, and east's end of
  stream carries the acknowledgement of the reply, so west's send queue is empty before east's
  guest powers off. `call` ends OK in every case once it has the reply, and prints one line for
  how the close ended: `end of stream acknowledged`, or the reason it was not (the server's end of
  stream did not arrive within `EXCHANGE`, the acknowledgement did not arrive within `LINGER`, or
  the `SIOCOUTQ` call failed, with its error).
- D3: the wait is a function of the probe, `close_acknowledged(queued, linger)`, that polls a
  given reader of the send queue until it returns 0 or `linger` has passed; `call` passes the
  socket's `SIOCOUTQ` reader and `LINGER`. The probe's unit tests give it a scripted reader.
- D4: if the `Firecracker VM` job of the wave's pull request fails this case again with D2 in
  place, the case is quarantined in the test: `#[ignore = "<reason>, story:qemu-pair-reply-acknowledged"]`
  and a `not test(=microvm::two_qemu_instances_reach_each_other_over_tcp)` filter on `check:vm`'s
  `--run-ignored all` in `Taskfile.yml`, the only case where `Taskfile.yml` is touched. No product
  crate is changed in either case.
- D5: wave 44's `story:control-binds-instance-listeners` also adds a line at the end of
  `CHANGELOG.md` `[Unreleased]` `### Fixed`; wave/44 forked before this story, so when wave/44
  merges main its line goes after this story's line.

## Acceptance

- `probe::a_calling_probe_waits_for_the_servers_end_of_stream`
  (`crates/spindle-qemu/tests/spindle-qemu/probe.rs`, a host test of the built probe, no VM): a
  test server writes the reply line and holds its write side open for 1 s before it shuts it down;
  `call` prints the reply and exits 0 no earlier than 1 s after the line was written. Red on the
  base, where `call` exits as soon as it has the line.
- `probe::a_calling_probe_reports_its_close_acknowledged`: on loopback, `call` prints the reply,
  then `end of stream acknowledged`, and exits 0. Red on the base, which prints no such line.
- `probe::a_calling_probe_ends_ok_when_the_server_resets_after_its_reply`: a test server writes the
  reply line, then closes with `SO_LINGER` 0 (a reset); `call` prints the reply, one line naming why
  its close was not acknowledged, and exits 0.
- The probe's unit tests (`src/bin/probe.rs`, `mod tests`):
  - `close_acknowledged_waits_until_the_queue_is_empty`: a reader that returns 21, 21, then 0 is
    polled three times and the result is acknowledged. A `close_acknowledged` that returns without
    polling fails it.
  - `close_acknowledged_gives_up_after_linger`: a reader that always returns 21, with a 200 ms
    linger, returns not acknowledged no earlier than 200 ms and no later than 1 s.
  - `close_acknowledged_reports_a_failed_read`: a reader that returns an error ends the wait with
    that error at once.
- `probe::a_serving_probe_exits_once_its_reply_is_sent` and the `adversary_w40_u3` cases pass
  unchanged.
- Before any D4 filter, the VM case passes 20 of 20 runs of `task check:vm` on this host, each
  within the 60 s test bound, and the count is recorded in the story's Delivered section: a
  regression guard, since it also passed here before.
- The `Firecracker VM` job of the wave's pull request runs the case green, or, under D4, the diff
  holds the `#[ignore]` reason and the `Taskfile.yml` filter and that job's log names the case on
  no PASS, FAIL or SKIP line (the count of tests run moves with the tests this story adds).
- The unit touches only `crates/spindle-qemu/src/bin/probe.rs`, the spindle-qemu tests,
  `CHANGELOG.md` (`### Fixed`) and, under D4 only, `Taskfile.yml`'s `check:vm` filter.

## Delivered

Wave 43, unit U2, merged into wave/43 at 07fc72443 (unit a32c17370, adversary merge 9f9da36cd of dd147ff9d). The adversary found no red case; its 4 cases catch three mutants of `call` the unit's own cases missed (no write-side shutdown, no acknowledgement wait, a linger of 0).

Changed from the plan, during the wave:

- The wait is `close_acknowledged`, which polls a given reader of the send queue; its unit tests in the probe binary give it a scripted reader, so the loopback cases do not race the kernel.
- `call` checks its `EXCHANGE` deadline only after a read returns data; a server that trickles a byte every 30 s could hold it for about twice `EXCHANGE`. `serve` never trickles, so this is recorded and not changed.
- No quarantine was needed: `check:vm` passed 20 of 20 runs with the pair case, slowest run 23.8 s.
- The CHANGELOG line landed under [0.36.0] in the merge and was moved to [Unreleased] ### Fixed (955afbdf1).
