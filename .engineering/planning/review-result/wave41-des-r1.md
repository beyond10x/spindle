---
format: aep.planning-md/3
id: review-result:wave41-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 41
relations:
- reviews: story:qemu-console-helper-built-once
- reviews: story:qemu-network-isolation-case-fast
- reviews: story:vm-tests-under-the-runner-budget
- reviews: story:admission-durations
revision: 1
---
approve

U3 'no wire change' holds against every reader: spindle.observe.Sample.histograms is a plain list (ess/domains/observe.yaml:177-209); Control::frame and Hub::sample pass the JSON through (control.rs:620-636, hub.rs:109); InstanceScreen.vue:62 iterates the list. U1's three stories are chained by depends_on edges, each with its reason (adversary.rs). No cycle. Note: omitting empty histograms leaves the all-filled worst case unchanged (out of lane; acceptance).
