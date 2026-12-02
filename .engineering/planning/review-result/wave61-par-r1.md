---
format: aep.planning-md/3
id: review-result:wave61-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 61
relations:
- reviews: story:otlp-trace-export
revision: 1
---
approve

**What you read**
- One artifact, `story:otlp-trace-export`.
- Its body at `<local path>`, and the stored draft (revision 3).
- Commands: `aep plan artifact show` for the story, `story:trace-crosses-processes`, `story:wasi-externals-over-http`, `story:telemetry-frame-capacity` and `story:console-span-waterfall`; `aep plan artifact graph`; `aep plan artifact list`.
- `grep` over `.engineering/planning/story/*.md` for `environment.rs`, `calls.rs` and `egress`, then `aep plan artifact show` for each hit's status.
- `sed` and `git grep` at 9a5d8cf6 to check the cited lines in `environment.rs`, `calls.rs`, `observe.rs`, `surface.rs`, `metrics.rs`, `serve.rs`, `main.rs`, `egress.rs`, `tests/spindle-cli/main.rs` and `ess/domains/observe.yaml`.

**Part 3, surfaces and reads**
- Placement: the set is one story, so no pair collides inside it. Surfaces by file: 21 cited, 2 inferred (`crates/spindle-cli/src/otlp.rs` and `crates/spindle-cli/tests/spindle-cli/otlp_export.rs`, both files that do not exist yet). Unplaceable: 0.
- Both inferred files are new, and the body says so.
- The story's `Would collide with` section names the shared files with drafts and with `story:request-span-tree`. Those pairs are ordered by the `depends_on` edge or placed in other waves.
- Acceptance reads traced to a producer in the set: 0, because the set is one story.
- Acceptance reads traced to producers outside the set: 4.
  - The trace route, `request_spans::an_open_match_has_its_spans` and the `spindle-trace/1` shape come from `story:request-span-tree`. The `depends_on` edge is recorded.
  - `ess/fixtures/observe/traces/rally-open-match.json` and `trace_nouns::*` come from `story:trace-nouns-specified`. That story is delivered. The edge is recorded transitively, since `story:request-span-tree` depends on it.
  - The families and `KEPT_LABELS` guards read the 32 families from earlier delivered stories.

**Part 4, what I could not establish**
- Every line citation I checked at 9a5d8cf6 matched the body. Wave 60 is not on `main` yet, so the implementor must re-read the lines after the merge.
- The stored draft is older than the body. It still lists `crates/spindle-ingress/src/observe/otlp.rs` and lacks `environment.rs`, `calls.rs` and `main.rs`, and it carries the acceptance tag. The coordinator must write the body's scope and drop the tag when it records the move. This changes nothing for a lone wave 61 U1.
- The body says "No open story names `environment.rs` or `calls.rs`" (`otlp-trace-export.md:480`). `story:wasi-externals-over-http` (draft) cites `crates/spindle-cli/src/calls.rs` once, as the model to follow, at `.engineering/planning/story/wasi-externals-over-http.md:18`. It lands on a WASI crate, not on `calls.rs`, so it does not collide. "Changes" would be the exact word.
- `story:trace-crosses-processes` has no `depends_on` edge to this story. It follows in a later wave and is outside the set, so I make no finding. Its scope names `crates/spindle-ingress/src/observe/traces.rs`, which this story leaves unchanged, so the two do not collide on a file. Its own critics should decide whether it needs the edge, since the body says it reuses this story's mapping.
- `ess/domains/observe.yaml:812` still reads "The 32 families specified with the vocabulary" and will not match 33 families. This belongs to the acceptance and design critics, not to parallel safety.

```findings
[]
```
