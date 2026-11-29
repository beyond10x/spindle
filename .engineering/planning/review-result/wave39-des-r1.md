---
format: aep.planning-md/3
id: review-result:wave39-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 39
relations:
- reviews: story:process-tests-hold-their-ports
- reviews: story:stdin-sigterm-cleanup-steady
- reviews: story:feed-wait-under-load
- reviews: story:store-and-kernel-durations
- reviews: story:readiness-test-steady-under-load
revision: 1
---
needs-revision overall. Two of the five wave stories and the draft need changes. U1, U2 and U5 are approve.

Per-story verdicts:
- `story:process-tests-hold-their-ports` — approve
- `story:stdin-sigterm-cleanup-steady` — approve
- `story:feed-wait-under-load` — needs-revision (warning)
- `story:store-and-kernel-durations` — needs-revision (warning)
- `story:readiness-test-steady-under-load` — approve
- `story:request-histogram-operation-labels` (draft, not in the wave) — needs-revision (warning)

Findings (paths under `.engineering/planning/story/`):

- `story:feed-wait-under-load` — warning — it holds two separable fixes under one outcome. The kernel wait change (`PUBLISH_WAIT`, wait while an older write transaction is open, fail at once when none) and the lane order (`.config/nextest.toml`, head test before `postgres-heavy`) each have their own cause and acceptance, and neither needs the other. The body itself says the wait change cannot meet the 15 s limit: "would now fail even when the wait succeeds" (`feed-wait-under-load.md:42-43`). Only the ordering does that. Split the kernel wait into its own story, or state why they ship together. Citation: `feed-wait-under-load.md:30,42-43,108`.
- `story:store-and-kernel-durations` — warning — the admission gauge is a second, separable thing. It travels through `admit_timed`, `Reader` and `exposition` (`:73`, `:180`). The store and decision timing travels through `CountingStore`, `Record::Stored` and `Record::Decided`. The decision time depends on the store time, which keeps those two together. The admission acceptance (`:90-91`) reads nothing the store timing writes. The only shared surface is registering families in `metrics.rs` and `families.json`. Split admission into its own story. The trade-off is an ordering edge on that shared file, as the draft story already carries. Citation: `store-and-kernel-durations.md:73,90-91,180`.
- `story:request-histogram-operation-labels` — warning — its body claims work `story:store-and-kernel-durations` already does. That story's D2 puts `domain` and `name` into `SPECIFIED_LABELS` (`store-and-kernel-durations.md:166-167`). This draft lists `SPECIFIED_LABELS` as a file to edit and proposes the same addition. Drop that file and that proposed decision. Say only that the request histogram's labels are added, with `domain` and `name` already specified by its `depends_on` target. Citation: `request-histogram-operation-labels.md:66,82`.

What I read: six stories (`aep plan artifact show`), `relations`, `graph` (203 `depends_on` and `blocks` edges, whole graph walked, including edges outside the set), `validate` (reports `valid`, plus stale `review-result` lines that are not mine), and `waves`. I traced 12 acceptance reads to a producer in the set. Edges record 9 of them. Two are against `story:metric-families-route` and `story:observe-label-vocabulary`; those are outside the set but declared. The 12th, on `README.md` and `docs` text, has no producer in the set. The draft's `depends_on` on `story:store-and-kernel-durations` is recorded. U5's seed readiness tests use `serve`, not the stdin arm U2 changes, so they read no sibling's output. No cycle; the draft's `depends_on` edges all end at `story:store-and-kernel-durations`. I also confirmed ceb90c3e4 is an ancestor of the tree, and that `seed.rs` calls `publish()` at `:926` before the end line at `:939`.

What I could not establish:
- The cited line numbers `metrics.rs:848-849` for `the_exposition_is_written_byte_for_byte_as_before` are wrong in `store-and-kernel-durations.md` and the draft. The test is at `metrics.rs:1004` at both 9e4fdd80f and HEAD. That is the acceptance critic's lane.
- The draft's acceptance does not say the four tests that pin the request histogram's labels are updated (`observe.rs:457`, `adversary_prometheus.rs:238`, `metrics.rs`). Out of my lane.
- Whether U3's "wait while an older write transaction is open" has a ceiling is acceptance and scope. Out of my lane.
- `story:view-read-families`, `story:binding-external-timer-durations` and the draft all depend on `story:store-and-kernel-durations` and edit `metrics.rs` and `families.json`. No edge runs between them. They are outside this wave, so that is the parallel-safety critic's.

```findings
- file: .engineering/planning/story/feed-wait-under-load.md
  line: 42
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the story holds two separable fixes, the kernel feed-wait semantics and the lane order that gets the head test under 15 s, which share no cause or acceptance; split the kernel wait into its own story or state why they ship together"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 73
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the admission gauge (admit_timed, Reader, exposition) is a second thing beside the store and decision timing (CountingStore, Record::Stored, Record::Decided) and its acceptance reads nothing the store timing writes; split it into its own story, trading an ordering edge on metrics.rs and families.json"
- file: .engineering/planning/story/request-histogram-operation-labels.md
  line: 82
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the body proposes putting domain and name into SPECIFIED_LABELS and lists that constant as a file to edit, which story:store-and-kernel-durations D2 already does before this story runs; drop the claim so only one story owns it"
```
