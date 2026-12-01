---
format: aep.planning-md/3
id: review-result:wave59-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 59
relations:
- reviews: story:trace-nouns-specified
revision: 1
---
approve

I extracted 8 promises from `epic:runtime-observability-depth` and traced all 8 to the story's outcome, scope or exclusions. Nothing is a gap, a reach beyond the parent, a doubled claim or a silent narrowing.

The promises, each with where the story claims it:
1. Trace and span nouns are declared in `spindle.observe` before the three tracing stories (`runtime-observability-depth.md:89-91`). The story's Outcome and D1 claim this.
2. "its trace id in the request log" (`:35-36`, `:63-64`). The story claims it as `RequestRecord.trace_id`, optional (Outcome, D9).
3. "one span tree per request" (`:35`). The story claims the `Trace` and `Span` nouns, flat list (D2, D6, D8).
4. Delivery row 6 depends on 1 and `story:console-pages-specified` (`:105`). The story's relations state this.
5. Story 6 runs after `story:console-pages-specified` because both edit `observe.yaml` (`:118-120`). The story's Would collide with section states this.
6. Story 6 stays out of the stories that write, export and carry traces (`:106-109`). The story's Not in this story section says so.
7. The epic excludes persistence of traces across a restart (`:127`). The story repeats the exclusion.
8. The epic excludes any dashboard or page (`:125`). The story repeats the exclusion.

The three named consumers (`request-span-tree.md:42-50`, `otlp-trace-export.md:31-35`, `trace-crosses-processes.md:37-42`) need only nouns the story specifies. Those are the root ingress span, the `command`, `store`, `binding`, `view` and `external` levels, labels, 32-hex and 16-hex ids, and a parent held by another process. Every line cite I opened matched the tree.

**What you read:** 6 artifacts, plus the story body from the scratch file.
- Read: the epic, the story as the store holds it, the three consumer stories, `story:console-span-waterfall`, and `epic:runtime-observability` lines 55-62.
- Commands: `aep plan artifact show story:trace-nouns-specified` and `aep plan artifact graph`.
- Cites spot-checked in the tree: `docs/design/observe.md:308-316`, `Taskfile.yml:5-9` and `:439-480`, `ui/src/api/types.test.ts:106-124`, the fixture directories and `AGENTS.md:20-24`.

**What I could not establish:** none that moves the verdict. Four unease items, none of which set it:
- `SpanResult` (D7) and its meaning for `refused` and `failed` are not named by any epic sentence or consumer body; only the story's own text and its older draft carry them. They are traceable through "How a result maps to OTLP's status is `story:otlp-trace-export`'s", so I left it.
- `story:console-span-waterfall` (`console-span-waterfall.md:11`, `:26-32`) `depends_on` this story and reads its fixture directory. The story's Relations name only the three tracing stories as resting on it. This is an omission in the relations list, not a gap in the epic.
- `.engineering/planning/` is "not touched", so the epic still says "needs the owner's acceptance" (`runtime-observability-depth.md:64`, `:105`, `:131-136`). `epic:runtime-observability`'s Out line (`:57-58`) is untouched too. The caller records the D58 A acceptance in the store.
- D8's Consequence says `story:request-span-tree`'s `children_nest_in_their_parent` (`request-span-tree.md:73`) "takes this rule" in its refresh, with no owner named beyond that story's own later critics. Out of my lane: that is a design and acceptance matter.

```findings
[]
```
