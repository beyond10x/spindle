---
format: aep.planning-md/3
id: review-result:wave56-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 56
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
approve

Parallel safety of `story:cross-component-view-refused`, wave 56 U1, which runs alone.

The set has one item, so no pair can collide inside it. The story's relations name three producers: `story:run-one-component`, `story:front-ingress` and `story:view-paging`. All three are delivered, and each has a `depends_on` edge. Two points below are notes, not blockers.

Part 3, surfaces:
- **Placed:** 1 item cited, 0 inferred, 0 unplaceable. Its code surfaces are cited, and the test modules and the fixture are marked inferred in the body's Scope. These are `split_view.rs`, the new ingress test module, `split-view/` and the helper visibility change in `front.rs`. All of them are files this story creates or edits itself, so nothing else in the set could touch them.
- **Acceptance reads:** 0 traced to a producer inside the set, since the set has one item. Three were traced to producers outside it: the `front.rs` helpers and `front-split/environment.toml` (from `story:front-ingress`), `Host::component` (from `story:run-one-component`) and view paging (from `story:view-paging`). All three have a `depends_on` edge in the store, so 3 of 3 are recorded.

Notes:
- **Precondition.** `story:front-ingress` still reads `active` in the store, and its code is on wave/55 at 8054cd589, not yet on main. The brief already starts U1 from main after pull request 153 merges, and the body says this at `cross-component-view-refused.md:32-34`. The wave must not start before the merge, because the helpers reused at `:280-282` exist only on that branch.
- **Store scope is stale.** The store record's scope lists `crates/spindle-host/src/view.rs`, which the body now treats as read-only (`:300`). It omits `host/reader.rs`, `lib.rs`, `component.rs`, `front.rs` and `main.rs`, which the body names (`:249-272`). The store scope is the surface `aep plan artifact waves` orders by, so it should be rewritten to the body's Scope when the story is promoted. This is a store update, not a plan defect.

Out of my lane, outside the set, so I give no verdict on them:
- `story:component-process-observe` scopes `crates/spindle-cli/src/component.rs` and `crates/spindle-ingress/src/observe.rs`. The body already names this overlap at `:313-315`.
- `story:cross-component-reads-in-deploy-and-embed` (draft, no `epic:split-run` decomposition) concerns `Surface::new` in `spindle-embed` and `spindle-control`. The body's "Not touched" list (`:302-303`) is consistent with it.

Out of my lane: whether the acceptance cases are checkable (acceptance), whether D1 to D4 are the right split (design), and whether the epic's outcome is covered (scope).

```findings
[
  {"file": ".engineering/planning/story/cross-component-view-refused.md", "line": 32, "category": "parallel-safety", "severity": "note", "verdict": "approve", "origin": "introduced", "message": "The edge to story:front-ingress is recorded, but that story's code (the front.rs helpers reused at :280-282) is only on wave/55 until pull request 153 merges; U1 must start from main after the merge. Precondition, not a collision. Cited: body :32-34 and :280-282."},
  {"file": ".engineering/planning/story/cross-component-view-refused.md", "line": 249, "category": "parallel-safety", "severity": "note", "verdict": "approve", "origin": "introduced", "message": "The store record's scope (view.rs, surface.rs, host.rs, fixtures) is older than the body's Scope: it lists view.rs, which the body treats as read-only (:300), and omits reader.rs, lib.rs, component.rs, front.rs and main.rs. Update the store scope when the body is promoted so the waves ordering reads the real surface. Cited: store scope against body :249-272 and :300."}
]
```
