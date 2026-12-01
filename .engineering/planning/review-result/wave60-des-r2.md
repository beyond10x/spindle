---
format: aep.planning-md/3
id: review-result:wave60-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 60
relations:
- reviews: story:request-span-tree
revision: 1
---
approve

The revision closes the round-1 finding. D1 A now makes a span handle the pair (arming generation, index). A parent from another arming, or opened on an unarmed thread, opens no span. A suppressed frame also keeps out the stale envelope's command, its store and external spans, and anything it stages. The new in-process case `spans::a_parent_from_another_arming_opens_no_span` holds the check. The served case `request_spans::a_stale_envelope_opens_no_span_in_a_later_request` drives the real `settle_here` early return. The generation check holds either way, even if the fallback test hook is used. The family table is now exact, and the command span is no longer claimed to equal the decision sample.

The set shape is unchanged: no cycle and no new edges needed. The `depends_on` edges to the four duration and queue stories, the `trace-nouns-specified` edge, and the two consumer edges still stand. I traced the same six acceptance reads as in round 1, plus one new one: `spindle_bindings_total{carried="delivered"}`. That family comes from the already-implemented duration and queue stories, which this story already depends on, so no new edge is needed.

What I read: the diff of the round-0 and revised bodies, and the revised sections against the tree at ff2b35a4. The citations I checked hold:
- `host.rs:3252-3265` (the early return), `:3278-3283` (`staged_envelopes`) and `:2831-2834` (`Record::Command` and `Record::Decided` emitted around `execute`).
- `counters.rs:322-337` (`Record::Command` timed by `elapsed`) and the `Carried::Delivered` variant in `port.rs:281-290`.
- `spindle_bindings_total` exists in `observe/metrics.rs`.

Not established, or outside my lane:
- The generation counter is per thread, so two threads' armings can share a number. A handle only rides `staged_by` on the host's thread, so this is safe if the host is always driven from one thread. I did not confirm that. A process-wide atomic counter would remove the question.
- Not confirmed: whether any single-process specification reaches the early return. The body states this openly and names the `#[doc(hidden)]` hook beside `Host::staged_envelopes` as the fallback.
- `spindle_bindings_total{carried="delivered"}` counts at receive, while the binding span opens at `invoke`. They are equal on rally. The case's claim is limited to rally, so I left it alone.
- Whether the new cases are checkable and fast enough belongs to the acceptance critic.

```findings
[]
```
