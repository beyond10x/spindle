---
format: aep.planning-md/3
id: review-result:wave60-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 60
relations:
- reviews: story:request-span-tree
revision: 1
---
approve

This is a one-story set, so no pair within it can collide. The body's collision claims hold against the tree at ff2b35a4, except one stale claim and a few notes.

**Surfaces (part 3).** The surface of 1 item is established, with 1 unplaceable. Its yaml scope has 32 paths: 25 cited and 7 inferred. The inferred ones are `spans.rs`, `observe/traces.rs`, `Cargo.lock`, and the new test modules `tests/spindle-telemetry/spans.rs` and `tests/spindle-cli/request_spans.rs`. Each is a new file or a lock entry, so inference is the honest label. The scope is not drawn too wide: it comes to one telemetry collector, the host's command and binding spans, the ingress trace route, one CLI flag, one spec field with its projections, and documents.

**Reader beside producer.** I traced 3 acceptance reads to a producer, and none is a producer inside the set. The edges the store records are `depends_on` `story:trace-nouns-specified` (3 reads), plus the four duration and family stories the store lists.
- `trace_nouns::problems` is at `trace_nouns.rs:220`, and `adversary_w59_u1.rs:13` imports it as the body says. It is delivered in wave 59 and a `depends_on` edge records it.
- `observe.rs:84` is `fn serve(...)`.
- The `served-review` and `adversary-served-cascade-retry` fixtures exist, and `on_failure: retry` is at `system.yaml:42`.
- `ess/fixtures/observe/metrics/families.json` and `kpi/baseline/{runtime,test}.json` exist.

**Line checks.** I checked these cited lines and they match:
- `host.rs:1012`, the `staged_by` field
- `host.rs:2793`, the start of the command
- `listener.rs:1120`, the `started` instant
- `tests/spindle-cli/main.rs:152`, `mod trace_nouns;`

**Wave 60.** The story runs alone, so the collisions `aep plan artifact waves` prints against other stories (`cli.rs`, `serve.rs`, `observe.rs`) are not live. Everything it collides with is delivered, or a draft that sits behind it by edge or by "not in the same wave".

**Notes, none blocking.**
1. The body says `story:loaded-runner-writer-verdict-flake` touches `host.rs` around `reset_to`. The store scope of that story lists only host test files, `CHANGELOG.md` and `kpi/baseline/test.json`, with no `host.rs`. The story is test-only and merged, so the sentence is stale. Remove it or reword it to the real shared files, `CHANGELOG.md` and `kpi/baseline/test.json`.
2. The store's scope for `story:request-span-tree` (revision 4) is not the body's yaml scope. It lists `port.rs`, which the body now leaves unchanged, and omits `host.rs`, `counters.rs`, `lib.rs`, `router.rs`, `listener.rs` and the other paths. Once the body is applied, the store scope must be rewritten. Otherwise `aep plan artifact waves` places later stories (`story:otlp-trace-export`, `story:trace-crosses-processes`) against the wrong surface, and the `host.rs` collision with the drafts listed in "Would collide with" would be invisible to it.
3. The "Shared everywhere" line names `CHANGELOG.md`, `AGENTS.md` and `crates/spindle-cli/tests/spindle-cli/main.rs`. It does not name `Cargo.lock`, `kpi/baseline/test.json` or `crates/spindle-telemetry/tests/spindle-telemetry/main.rs`, which are also touched by whichever stories add dependencies, tests or the test count. This is harmless while the story runs alone.

Out of my lane: the acceptance case `the_view_has_its_route` is inferred from rally's route template. That is for the acceptance critic.

```findings
[
  {"file": ".engineering/planning/story/request-span-tree.md", "line": 446, "category": "parallel-safety", "severity": "note", "verdict": "approve", "origin": "introduced", "message": "Claims story:loaded-runner-writer-verdict-flake touches host.rs around reset_to. Its store scope (cited) lists only host test files, CHANGELOG.md and kpi/baseline/test.json, and it is merged. The claim is stale; the real shared files are CHANGELOG.md and kpi/baseline/test.json."},
  {"file": ".engineering/planning/story/request-span-tree.md", "line": 443, "category": "parallel-safety", "severity": "note", "verdict": "approve", "origin": "introduced", "message": "The 'Shared everywhere' line omits Cargo.lock, kpi/baseline/test.json and crates/spindle-telemetry/tests/spindle-telemetry/main.rs, which the scope lists (Cargo.lock inferred). Harmless while the story runs alone; matters if a later story adds a dependency or test in the same wave."},
  {"file": ".engineering/planning/story/request-span-tree.md", "line": 7, "category": "parallel-safety", "severity": "note", "verdict": "approve", "origin": "undecided", "message": "The store scope (revision 4) differs from this body's yaml scope: it lists port.rs (now unchanged) and omits host.rs, counters.rs, lib.rs, router.rs, listener.rs and the rest. Rewrite the store scope when the body is applied, or `aep plan artifact waves` will not see this story's host.rs and observe.yaml surfaces when it places the later tracing stories."}
]
```
