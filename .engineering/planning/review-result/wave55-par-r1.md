---
format: aep.planning-md/3
id: review-result:wave55-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 55
relations:
- reviews: story:front-ingress
revision: 1
---
needs-revision

- story:front-ingress — the acceptance guard at 274-276 reads store state (the ADR section and its `decides` edge) that the unit cannot write. The brief says the coordinator writes both at merge and the implementor never writes the store. The body still says "the unit adds" and "the unit amends" (32-33, 110-120) and lists the ADR as a unit surface (328-332). The `--from <file>` amendment text has no named author or location. So the guard cannot be checked in the implementor's pass. The body should either hand the section text to the coordinator as a deliverable of the unit, with a named path, and make the guard a coordinator check at merge. Or it should drop the store write from the unit. Cited, both ends in the body: <local path> and :328-332.

- story:front-ingress — the acceptance reads state that story:committed-events-survive-restart produces and no `depends_on` edge records it. That story is active, in wave 54, and unmerged to main. The acceptance reads the 26-entry `REFUSED_WITH_COMPONENT` slice and the `RunComponent` conflicts without `state` (270-273, 353-359). The store shows only `depends_on story:run-one-component` and `story:http-caller-proves-actor`. The story edits the same files (`cli.rs`, `component.rs`, `main.rs`, `AGENTS.md`, `CHANGELOG.md`), and the body names it at 353-367, so the collision is not unnamed. What is missing is the edge, or a stated gate "starts only after wave 54 is on main". The 47.8 s step time at 284 likewise reads wave 54's `story:test-step-headroom` output. Cited: `aep plan artifact graph` (edges of story:front-ingress), front-ingress.md:353.

**What you read.** One story body (r2) plus a diff against r1, the epic, the ADR, and `story:committed-events-survive-restart`, `story:cross-component-view-refused`, `story:kubernetes-render` and `story:deploy-launches-any-model`. I ran `aep plan artifact show`, `graph` and `relations`, and read `cli.rs` 1315-1350 and `run_component.rs` 1010-1056 at 27f749ad8. The 26-entry count of `REFUSED_WITH_COMPONENT` checks out.

**What I could not establish**
- Surfaces: the set holds one item. Its surfaces are 8 cited and 3 inferred (`front.rs`, `Exchange` additions, the fixture); none are unplaceable. A set of one has no pair that can collide.
- Acceptance reads: I traced 2 to a producer, and 0 are recorded by a `depends_on` edge. They are the ADR section (producer: the coordinator at merge) and the wave-54 slice and step time (producer: story:committed-events-survive-restart).
- The store draft of the story is older (revision 4, scope names `forward.rs`). I judged the body file as briefed.
- Out of my lane: the store's scope for this story still lists `crates/spindle-ingress/src/forward.rs`, which the body now rejects (D7). That is a store sync for the coordinator.

```findings
- file: <local path>
  line: 274
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the ADR-amendment acceptance reads store state (the section and the decides edge) that the coordinator writes at merge, while the body says the unit adds it (32-33, 110-120, 328-332); the body names no author or path for the --from text and no one in the unit can run the guard, so it should be a deliverable handed to the coordinator with a named path and a coordinator-run check, or leave the unit's scope"
- file: <local path>
  line: 353
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance reads the 26-entry REFUSED_WITH_COMPONENT slice, RunComponent conflicts without state and the post-wave-54 step time, all produced by wave 54 stories (story:committed-events-survive-restart is active, unmerged to main), and no depends_on edge runs from story:front-ingress to it; record the edge or state that the story starts only after wave 54 is on main"
```
