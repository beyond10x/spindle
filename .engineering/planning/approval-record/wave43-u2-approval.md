---
format: aep.planning-md/3
id: approval-record:wave43-u2-approval
kind: approval-record
status: accepted
title: Wave 43 adds the QEMU pair case's end-of-stream exchange, in test code only
relations:
- decides: story:qemu-pair-reply-acknowledged
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T11:05:20Z", actor: "human:operator", revision: 2}
---
Wave 43 takes `story:qemu-pair-reply-acknowledged` as U2, on the operator's order of 2026-11-29
after the QEMU pair case failed on the release pull request of 0.36.0: fix it in the test, or
quarantine it there, never in production code.

The calling probe reads to the server's end of stream, closes, and waits at most `LINGER` for its
close to be acknowledged before its guest powers off; the serving probe stays as wave 40 left it.
Only the guest test binary `spindle-qemu-probe`, the spindle-qemu tests and `CHANGELOG.md` change,
and `Taskfile.yml` only if the case is quarantined.

Plan critics: round 1 asked for revisions in all four lanes (the first design brought back the
wait wave 40 removed); round 2 approved design and scope; acceptance approved after round 3's two
findings were fixed. Release 0.37.0 follows the wave.
