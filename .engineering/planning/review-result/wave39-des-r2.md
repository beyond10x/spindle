---
format: aep.planning-md/3
id: review-result:wave39-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 39
relations:
- reviews: story:process-tests-hold-their-ports
- reviews: story:stdin-sigterm-cleanup-steady
- reviews: story:feed-wait-under-load
- reviews: story:store-and-kernel-durations
- reviews: story:readiness-test-steady-under-load
revision: 1
---
approve

All five wave stories and both drafts hold together as a set. Each round 1 design finding is resolved. I found no new findings.

Per-story verdicts, none with findings:
- `story:process-tests-hold-their-ports` — approve
- `story:stdin-sigterm-cleanup-steady` — approve
- `story:feed-wait-under-load` — approve
- `story:store-and-kernel-durations` — approve
- `story:readiness-test-steady-under-load` — approve
- `story:request-histogram-operation-labels` (draft) — approve
- `story:admission-durations` (draft) — approve

Round 1 findings:
1. **`story:feed-wait-under-load`, two separable fixes — resolved.** Round 1 allowed "split, or state why they ship together". `.engineering/planning/story/feed-wait-under-load.md:32-34` now says why they ship together. The lane order keeps the test under 15 s, and the kernel wait removes the fixed 30 s that the filed Outcome names. Neither meets the Outcome alone. The reason is the Outcome's own conjunction rather than a technical coupling, but it is stated, as round 1 allowed. Line 30 and `:118-122` (D1) agree with it.
2. **`story:store-and-kernel-durations`, admission gauge — resolved.** `.engineering/planning/story/admission-durations.md` is a new draft that decomposes `epic:runtime-observability-depth` and has `depends_on: story:store-and-kernel-durations` (`:9-10`). Its hook and level decisions are proposed (`:86-90`). `store-and-kernel-durations.md` drops `admission.rs`, `reader.rs`, `observe.yaml` and the generated files from its scope. It names the split and the shared `metrics.rs` and `families.json` at `:124-127`, `:165-167` and `:174-175`. The ordering edge round 1 asked for exists in `aep plan artifact graph`. The decision time still depends on the store time, so those two stay together.
3. **`story:request-histogram-operation-labels`, `SPECIFIED_LABELS` claimed twice — resolved.**
   - The draft no longer lists `SPECIFIED_LABELS` as a file to edit. It says the constant "already holds `domain` and `name` from `story:store-and-kernel-durations`" (`request-histogram-operation-labels.md:70-71`).
   - Its proposed decision now says "No change to `SPECIFIED_LABELS`" (`:87-88`).
   - `store-and-kernel-durations.md:153-154` (D2) is the only place that adds the two labels.

New checks:
- No cycle: `validate` reports `valid`, and no `depends_on` or `blocks` edge returns to an item already passed. Every new `depends_on` edge ends at `story:store-and-kernel-durations` or at `story:observe-label-vocabulary` or `story:metric-families-route`, both already done.
- Acceptance reads: `the_families_route_lists_what_the_metrics_expose` (`observe.rs:1102`), `the_families_are_the_specified_families` (`metrics.rs:724`) and `an_aggregated_scrape_drops_the_specified_labels` (`metrics.rs:804`) all exist at the tree head. The ones that read what `story:store-and-kernel-durations` produces sit in the two drafts, and their edges are recorded.
- No horizontal slice: each unit leaves the tree working end to end.
- The citation `metrics.rs:848-849`, now described in the draft as lines of the aggregated test, matches the tree (the request histogram `_count` and `_sum` lines).
- The wave page matches the stories: units and the `CHANGELOG.md` overlap are stated, and the admission split and "no unit changes the spindle.observe model" are recorded.
- Round 1 already approved `story:process-tests-hold-their-ports` and `story:stdin-sigterm-cleanup-steady`. The "accepted additions" added in the revision stay in the same files and cases as each story's main change. The coordinator accepted them and the stories say so, so I raise no seam.

What I read: 7 artifacts (`aep plan artifact show` for the 5 wave stories and the 2 drafts, via the files under `.engineering/planning/story/`), `.engineering/waves/wave-39.md`, the round 1 report and the body of commit 52bf1b526. I ran `relations`, `graph` and `validate`, then `waves` for the full-set ordering. I read the declared `depends_on` edges of the set and its neighbours, including edges to artifacts outside it. I traced 6 acceptance reads to a producer: 4 to a sibling or an outside artifact and 2 to existing tree state. All 4 sibling or outside reads have an edge, and the other 2 have no producer in the set. I also checked the cited line numbers in `metrics.rs`, `sqlite.rs` and the two test files against the tree.

What I could not establish:
- Out of my lane (acceptance): the compile-time assert on each case's summed waits in `story:process-tests-hold-their-ports` is described under "Accepted additions" (`process-tests-hold-their-ports.md:60-67`) but has no bullet in `## Acceptance`.
- Out of my lane (parallel safety): `story:view-read-families`, `story:binding-external-timer-durations`, `story:request-histogram-operation-labels` and `story:admission-durations` all depend on `story:store-and-kernel-durations` and edit `metrics.rs` and `families.json`. No edge runs among them, and none of them is in this wave.
- `validate` also lists stale `review-result` lines. They are not mine.

```findings
[]
```
