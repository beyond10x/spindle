---
format: aep.planning-md/3
id: review-result:wave47-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 47 U1
relations:
- reviews: story:macos-lanes-within-budget
revision: 1
---
U1 adversary round 1: findings cover 9e1b518cc; cases 6c1c6389d on adv/w47-macos (scripts/gate-scripts.adversary-test.sh:378-429). Verdict NEEDS-CHANGE; executed 59 -> 67, red 8.

Findings (all introduced; the current CI, Taskfile and nextest config are correct, the check script lets wrong ones through):
- A1, A2 warning NEEDS-CHANGE :286: the within rule passes `|| true` and a task-level ignore_error.
- A3, A4 warning NEEDS-CHANGE :265: the task rule passes continue-on-error or if: false on the macOS test step.
- A5 warning CONFIRMED :269: the install rules require the digest variable, not the shasum check using it.
- A6 note :294: only the presence of default-filter is checked; a narrower filter passes.
- A7 note :277: extra nextest arguments (--ignore-default-filter) pass.
- A8 note :261: `cargo t` passes the cargo-test rule.
- J1 note Taskfile.yml:224: --no-run without -p builds 42 test targets of 19 members against about 21 of 11 packages before (old builds 112.8 s of the 173 s step, run 46290083039); outside the 120 s bound; macOS cost not measured.
- J2 note INFEASIBLE .config/nextest.toml:2: 120 s with 8 threads on a 3-core runner not measured; old tests 60 s across binaries, slowest 15.5 s.

Green attacks: filter selects the old set up to platform cfg (5 macOS-only, 13 Linux-only); feature unification adds no gated tests; doctests 0; install digests equal release asset digests; 60 s kill not escapable; within.sh exits 124 and falls back on BSD date.
