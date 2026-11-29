---
format: aep.planning-md/3
id: review-result:wave40-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 40
relations:
- reviews: story:feed-turn-wait-under-long-hold
- reviews: story:vm-guest-binaries-built-by-check-vm
- reviews: story:qemu-tcp-test-intermittent
- reviews: story:kernel-single-backend-features-build
- reviews: story:request-histogram-operation-labels
- reviews: story:small-view-writer-test-within-lane-bound
revision: 1
---
Verdict: needs-revision

Read: the bodies of the 6 stories and the new draft, `epic:runtime-observability-depth`, `story:store-and-kernel-durations` (current and as first filed, d8dd73c6a), the first drafts of U2 (ef3e53279) and U3 (fd5309386), `review-result:wave39-adversary-U3-r1`, the Delivered section of `story:feed-wait-under-load`, wave-39.md and wave-40.md. 15 promises in the parents: 13 fully covered, 2 narrowed. U1, U4, U5 and U6 cover their origins and reach no further. No story claims an item of the wave's Left out list.

Findings (all warnings):

- story:vm-guest-binaries-built-by-check-vm: the first draft promised that `check:vm` locates the Firecracker binary and kernel and exports where they are; this revision drops that ("stay host inputs, read as today") and no `Decided when scoped` entry or Left out line records the drop (story :37; first draft ef3e53279, lines 26 and 35).
- story:qemu-tcp-test-intermittent: the first draft required twenty runs of the whole spindle-qemu binary to pass; this revision only requires a report of the pass count, and nothing records that the bar was lowered (story :61-63; first draft fd5309386, line 26).
- story:vm-tests-under-the-runner-budget: the draft gives the tcp pair's 180 s wait as its reason and its outcome covers that test, while story:qemu-tcp-test-intermittent claims the test's single 50 s deadline; the draft does not say U3 takes the tcp pair (draft :22, qemu-tcp :58-59).

Not established: U4's origin (the wave 39 U3 implementor's report) is in no committed artifact; U2's D4 leaves the per-test `rustc` helper compile (`crates/spindle-qemu/tests/spindle-qemu/adversary.rs:269`) to a report line, and no draft carries it. Outside this lane: U6 has no `## Scope` or `## Decided when scoped` although wave-40.md:49-50 says every story holds both; U5's D4 quotes "the 18 families", now 21.
