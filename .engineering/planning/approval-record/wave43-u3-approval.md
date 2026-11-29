---
format: aep.planning-md/3
id: approval-record:wave43-u3-approval
kind: approval-record
status: accepted
title: Wave 43 checks the concurrent reads deadline by block starts, in test code only
relations:
- decides: story:concurrent-reads-deadline-case-steady
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T11:35:43Z", actor: "human:operator", revision: 2}
---
Wave 43 takes `story:concurrent-reads-deadline-case-steady` as U3, on the operator's order of
2026-11-29 after the case failed main's macOS job on the merge of release 0.36.0: two timing
failures in one day are a pattern, so the fix joins wave 43 beside the QEMU pair story; fix it in
the test, never in production code.

`joins` records the instant each block's first command begins and stops a block whose switch wait
ran past the deadline; the case asserts on those starts instead of a wall-clock bound on the whole
run. Only `adversary_concurrent_reads.rs` and `CHANGELOG.md` change; nothing in
`crates/spindle-host/src`.

Plan critics: round 1 approved scope and asked for revisions in acceptance and design (the mutant
had to fail the new check, and the load run had to show the old case fail); round 2 left one
warning each in acceptance and design, both fixed without another round. Release 0.37.0 follows
the wave.
