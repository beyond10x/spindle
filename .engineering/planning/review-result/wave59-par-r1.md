---
format: aep.planning-md/3
id: review-result:wave59-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 59
relations:
- reviews: story:trace-nouns-specified
revision: 1
---
needs-revision

The one story has two unnamed collisions in its "Would collide with" list and a stale store scope. Neither stops it running alone as wave 59 U1.

Findings:
- story:trace-nouns-specified — "Would collide with" lists only the stories that edit `ess/domains/observe.yaml`. Three other open stories share files this story edits, and the body names none of them.
  - `story:telemetry-frame-capacity` also lists `docs/design/observe.md` and `CHANGELOG.md` (inferred in its scope, `telemetry-frame-capacity.md:13,23,92`).
  - `story:spec-inputs-through-symlinks` also lists `AGENTS.md` (cited, adjacent `ess/` and spindle-spec rows at `:22` and `:23`), `CHANGELOG.md` and `crates/spindle-cli/tests/spindle-cli/main.rs` (both inferred) (`spec-inputs-through-symlinks.md:9-15,107`).
  - Remedies, without choosing: an ordering edge that records the shared file as its reason, or splitting the surface. The collision paragraph should also name that `CHANGELOG.md` and `main.rs` always collide, so the closing claim "no other story that edits `observe.yaml` runs in the same wave" is not read as the whole list. Cited: `.engineering/planning/story/trace-nouns-specified.md:300-307,318-330`.
- story:trace-nouns-specified — the store scope lists only 5 paths: `crates/spindle-observe-api`, `docs/design/observe.md`, `ess/domains/observe.yaml`, `ess/fixtures/observe/traces` (inferred), `ui/src/api/generated`.
  - The body edits more than that: `Taskfile.yml`, `ui/src/api/shapes.ts`, `ess/generated/jsonschema`, `ess/fixtures/observe/requests/traced.json`, `crates/spindle-cli/tests/spindle-cli/trace_nouns.rs`, `main.rs`, `AGENTS.md` and `CHANGELOG.md`.
  - `aep plan artifact waves` orders by scope, so it cannot see the collisions above until the scope is updated to match the body. The drafted store entry has to carry the body's file list before it is recorded.
  - Cited: `.engineering/planning/story/trace-nouns-specified.md:270-307` against `aep plan artifact show story:trace-nouns-specified`, scope block.

What I read: 1 story body, plus the store entries of its related stories (`request-span-tree`, `otlp-trace-export`, `trace-crosses-processes`, `console-span-waterfall`, `telemetry-frame-capacity`, `settle-error-keeps-report`, `spindle-spec-cites-source-by-symbol`, `spec-inputs-through-symlinks`). I ran `aep plan artifact show`, `list` and `relations`, and `git grep` over the open stories for `observe.yaml`, `OBSERVE_ROOTS`, `shapes.ts`, `Taskfile.yml`, `CHANGELOG.md` and `AGENTS.md`. I also checked the Taskfile line references, the `main.rs` module list, and who reads `ess/fixtures/observe/requests`.
- Surfaces: 12 of 13 files in the body are cited; `requests/traced.json` is inferred. None are unplaceable.
- Producer links: I traced 4 acceptance reads to producers in the set, and a `depends_on` edge records all 4. These are `request-span-tree` and `console-span-waterfall` reading the nouns, `otlp-trace-export` reading `request-span-tree`'s trees, and `trace-crosses-processes` reading `request-span-tree`'s tree.
- Existing edges: the store has `request-span-tree depends_on trace-nouns-specified`, and `console-span-waterfall depends_on trace-nouns-specified`.

What I could not establish:
- Whether `telemetry-frame-capacity` and `spec-inputs-through-symlinks` will be planned into wave 59. They are drafts with inferred scopes, so those two collisions rest partly on inferred surfaces, except `AGENTS.md`, which is cited.
- Out of my lane: the body's Relations paragraph does not name `story:console-span-waterfall`, which depends on it and reads its fixture. The dependency edge exists, so this is not a collision.

```findings
[
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 318, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the 'Would collide with' list covers only stories that edit ess/domains/observe.yaml; story:telemetry-frame-capacity also lists docs/design/observe.md and CHANGELOG.md (inferred, telemetry-frame-capacity.md:13,23,92), and story:spec-inputs-through-symlinks lists AGENTS.md (cited, adjacent rows 22/23), CHANGELOG.md and crates/spindle-cli/tests/spindle-cli/main.rs (inferred, spec-inputs-through-symlinks.md:9-15,107); the body names none of them. Remedies: an ordering edge recording the shared file, or splitting the surface"},
  {"file": ".engineering/planning/story/trace-nouns-specified.md", "line": 270, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the store scope of story:trace-nouns-specified lists 5 paths and omits Taskfile.yml, ui/src/api/shapes.ts, ess/generated/jsonschema, ess/fixtures/observe/requests/traced.json, crates/spindle-cli/tests/spindle-cli (trace_nouns.rs, main.rs), AGENTS.md and CHANGELOG.md that the body cites, so aep plan artifact waves cannot see the collisions above; the stored scope must carry the body's file list"}
]
```
