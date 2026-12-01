---
format: aep.planning-md/3
id: review-result:wave57-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
needs-revision

story:component-process-observe — the acceptance does not say how `shelf`'s `--observe-listen <ADDR>` address is held free while other tests run. The child binds that address itself: no handed-over descriptor exists for it, and the listening line names only the link address (`crates/spindle-cli/src/component.rs:546`). So a port picked on `127.0.0.1` and released can be taken by a test running beside it under nextest. The repository's rule for a listener the child binds is a loopback host of the case's own plus a port held for the case's life (`run_component.rs:9-12`, `ports` `:144-173`). The body applies that rule only to `the_split_counts_add_up` (body `:291-292`). It should name the same for `component_observe.rs`, or put those cases in `CASES` — .engineering/planning/story/component-process-observe.md:253

story:component-process-observe — the stored `scope` is not the same as the body's "Files the change lands on". The store still lists `crates/spindle-ingress/src/observe.rs`, which the body calls read only (`:416`). It is missing `crates/spindle-ingress/src/observe/topology.rs`, `crates/spindle-cli/src/main.rs`, the documents, `AGENTS.md` and `CHANGELOG.md` (body `:351-361`). `aep plan artifact waves` orders by `scope`, so planning that runs beside this wave checks collisions against the wrong files. The revision should record `scope` to match the body — .engineering/planning/story/component-process-observe.md:349 (`aep plan artifact show story:component-process-observe`, scope lines)

**What I read:** 1 artifact: the draft body in scratch and the stored revision 3 via `aep plan artifact show`. Also `aep plan artifact relations`, the list of active stories, and the statuses of 4 neighbours. In tree 6d220ff56: `component.rs:725-800`, `listener.rs:455-530`, `run_component.rs:1-200` and `:360-420`, `split_view.rs:1-150`, and the `notes` fixture's `system.yaml`. Also `git diff --stat origin/main..HEAD`.
- Surfaces: 1 item placed from cited files (only the name of the new module `component_observe.rs` is inferred), 0 placed only by inference, 0 not placed.
- Acceptance reads with a producer inside the set: 0. The set is one story running alone.
- Acceptance reads with a producer outside the set: 2. The `split-view` fixture and the `split_view.rs` launch come from `story:cross-component-view-refused` (on `wave/56`, not on `origin/main`). The `notes` fixture with `front.rs`'s helpers comes from `story:front-ingress`. The body names both as new `depends_on` edges (`:41-43`), and the store does not hold either yet. The body also says the story starts from main after pull request 155 merges, so no reader runs beside its producer.

**What I could not establish:**
- Whether recording the new body also rewrites the stored `scope` and relations. The caller does that.
- The time of `the_split_counts_add_up` (4 processes) and the 120 s test-step budget. That is out of my lane (acceptance or design).
- Whether `Host::component` opens on memory stores with nothing linked, for the ingress topology case. Out of my lane (design).
- Collisions with the draft stories under "Would collide with" are outside the set, and I did not judge them. The two other stories now `active` were both delivered in wave 56 and are not in flight beside this one.

```findings
[{"file": ".engineering/planning/story/component-process-observe.md", "line": 253, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the acceptance does not say how shelf's --observe-listen <ADDR> is held free while other tests run: the child binds it itself (no handed-over descriptor; the listening line names only the link address, component.rs:546), so a port picked on 127.0.0.1 and released can be taken by a test beside it under nextest; the repository's rule for child-bound listeners is a loopback host of the case's own plus a held port (run_component.rs:9-12, ports :144-173), applied only to the_split_counts_add_up (:291-292); name the same for component_observe.rs or put those cases in CASES"}, {"file": ".engineering/planning/story/component-process-observe.md", "line": 349, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the stored scope (aep plan artifact show story:component-process-observe) still lists crates/spindle-ingress/src/observe.rs, which the body calls read only (:416), and is missing crates/spindle-ingress/src/observe/topology.rs, crates/spindle-cli/src/main.rs, the documents, AGENTS.md and CHANGELOG.md (:351-361); aep plan artifact waves orders by scope, so the revision should record scope to match the body"}]
```
