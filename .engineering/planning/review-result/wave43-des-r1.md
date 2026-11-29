---
format: aep.planning-md/3
id: review-result:wave43-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 43
relations:
- reviews: story:control-process-metrics
revision: 1
---
Verdict: approve, no findings. Read at e92cf1e8c.

One story, an end-to-end slice: the hub keeps typed frames, `metrics.rs` gains a public writer,
and the routes, specification, tests and documents land together. 16 edges walked, no
`depends_on` cycle. Of 9 acceptance reads, 5 are produced by the story; the other 4 come from
`story:view-read-families`, `story:metric-families-route`, `story:observe-label-vocabulary` (each
with an edge) and the existing `/api/stream`. D2's 15 families equal the 15 `Key` arms of
`counted` (metrics.rs:774-826).

Note for the implementor: `Samples::text` (metrics.rs:497-509) writes a `# TYPE` line for all 25
`FAMILIES`, so the frame writer needs a family filter to write only D2's 15.
