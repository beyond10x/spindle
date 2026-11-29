---
format: aep.planning-md/3
id: approval-record:wave44-u3-approval
kind: approval-record
status: accepted
title: Wave 44 reads the guest exit through interleaved kernel records
relations:
- decides: story:qemu-exit-report-interleaved
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-11-29T14:27:05Z", actor: "human:operator", revision: 2}
---
Wave 44 takes `story:qemu-exit-report-interleaved` as U3, on the operator's order of
2026-11-29 after the Firecracker VM job of PR 129 read no exit from a guest that exited 0: a
kernel message landed inside init's exit report. It is the day's third VM failure.

One pure function in a new `console` module of `spindle-target` removes kernel records
(the kernel's six-digit timestamp prefix through its line end, last record first) and maps
cleaned offsets to raw ones. `reported_exit` takes the last report of the cleaned console and
looks for a kernel panic in the raw text after it; the Firecracker launcher gains a pure
`guest_status_on` that reads raw lines first and cleaned lines only when they give no status;
the test helper `guest_lines` reads the cleaned console. The guest init writers stay unchanged.

Plan critics: round 1 approved nothing (acceptance 2 blockers, design 1 blocker, scope 1
warning); round 2 approved scope and left only warnings in acceptance (3) and design (6), all
fixed without another round. Release 0.38.0 carries the wave.
