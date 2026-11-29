---
format: aep.planning-md/3
id: review-result:wave43-u2-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: approve, no findings.

All 7 promises traced (the operator's order: into wave 43, fix in the test, or quarantine there,
never in production code; wave 40's: `serve` does not wait for the caller's close, its other
callers keep passing, one shared deadline with both consoles printed). The round-1 blocker is
resolved: `serve` is unchanged and its cases pass unchanged. The round-1 warning is resolved:
`Taskfile.yml` is in scope for the quarantine only, and CI's `Firecracker VM` job runs
`task check:vm`, so the filter reaches it.

Notes passed on: a test left out by a nextest filter is not listed with its `#[ignore]` reason, so
D3's "listed among the skipped tests with its reason" may not be checkable as written; D2 does not
say what `call` does if its read for the server's end of stream times out after `EXCHANGE` (30 s).
