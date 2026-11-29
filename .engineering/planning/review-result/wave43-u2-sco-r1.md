---
format: aep.planning-md/3
id: review-result:wave43-u2-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: needs-revision (1 blocker, 1 warning).

1. Blocker. D1 reversed wave 40's delivered promise "The serving probe ends once its reply is sent
   and no longer waits for the caller to close the connection"
   (story:qemu-tcp-test-intermittent) without saying so, and would turn red
   `probe::a_serving_probe_exits_once_its_reply_is_sent` (tests/spindle-qemu/probe.rs:82-111) and
   `adversary_w40_u3::a_serving_probe_runs_until_its_reply_is_acknowledged`
   (adversary_w40_u3.rs:191-203).
2. Warning. D2's quarantine needs a nextest filter in `Taskfile.yml` or `.config/nextest.toml`,
   outside the story's scope and its diff bound.

"Never in production code" holds: release.yml ships only `b10x-spindle`, the workspace has
`publish = false`, and only `vm:guest-binaries` builds the probe. Notes passed on: wave 40 dropped
the wait for the caller's close because nothing resends a FIN once the calling guest has powered
off; the probe's host tests live in `tests/spindle-qemu/probe.rs`, not in `src/bin/probe.rs`.
