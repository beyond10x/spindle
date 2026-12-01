---
format: aep.planning-md/3
id: review-result:wave55-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 55
relations:
- reviews: story:front-ingress
revision: 1
---
needs-revision

The set is one story, so the five defects reduce to three checks. I found no cycle and no serialising chain. The edges I walked and read were the 4 declared on `story:front-ingress` (`serves`, `decomposes`, 2 `depends_on`) and the 2 inbound `depends_on` from `story:cross-component-view-refused` and `story:kubernetes-render`. I also checked `epic:split-run` and `architecture-decision-record:http-caller-proof` (`decides: story:http-caller-proves-actor`). All were outside the set as well as in it, and none forms a cycle. `aep plan artifact validate` reports `valid`.

The story is not a split abstraction. The component side (`run --component` accepting the trusted-caller flags) and the front side are two halves of one trust protocol (D2). Keeping them in one unit is right, and the seam is exercised by `the_front_forwards_the_proven_caller` and `a_component_refuses_a_caller_sent_around_the_front`.

I traced 4 acceptance reads of state outside the story's own code. Two are recorded by an edge and two are not.

| Acceptance read | Producer | Recorded by an edge |
|---|---|---|
| `REFUSED_WITH_COMPONENT` goes from 26 to 24 entries | `story:committed-events-survive-restart`, which removed `--state` from the slice | No |
| `RunComponent` conflicts that no longer hold `state`, so `--front` carries its own `--state` conflict | `story:committed-events-survive-restart` | No |
| The ADR amendment section and the `decides: story:front-ingress` edge | Coordinator, at merge | Not applicable, see finding 1 |
| The `run --component` and caller-header path that the front proxies | `story:run-one-component` and `story:http-caller-proves-actor` | Yes, both `depends_on` |

I confirmed the other tree references I read: 26 entries in the slice, `Route.component` is public (`surface.rs:129`), and the `laptop-processes.toml` and `trusted-caller` fixtures exist.

1. The ADR amendment is a deliverable that no unit-side step can produce or check. The body assigns it to the unit three times: "The unit amends `architecture-decision-record:http-caller-proof`" (`front-ingress.md:110`), the Outcome bullet at `:32-33`, and the Scope "part of the unit" line at `:328-332`. Its acceptance guard is `aep plan artifact show architecture-decision-record:http-caller-proof` printing the section and the edge (`:274-276`). The brief says the implementor does not write the planning store and the coordinator writes the amendment and edge at merge. The implementor therefore cannot make that acceptance line pass. A reader cannot check it before the merge. The unit has no text to hand the coordinator, because the section text is described at `:114-118` but not given. To fix it, state that the coordinator owns the store half and runs the two commands at merge. Make the guard a merge-time check, not a unit acceptance. Have the unit's report carry the amendment text as a file. Or drop the guard from the unit's acceptance and keep it as a wave-close check.

2. There is no `depends_on` edge from `story:front-ingress` to `story:committed-events-survive-restart`. The acceptance reads its product: the 26-to-24 count and the `--state` conflict (`front-ingress.md:270-273`, `:177`, `:353-358`). The scope also edits `RunComponent`, `Linking` and the `--component` help text, which that story changed. Its store status is still `active`, and the graph shows only the `run-one-component` and `http-caller-proves-actor` edges. The ordering holds in practice, because wave 55 starts from wave/54 after it merges. It is unrecorded, though, so `aep plan artifact waves` could place the two together. Add `depends_on story:committed-events-survive-restart` to the story. This is a real order constraint, not a shared-file trade-off.

Out of my lane: the acceptance critic would own whether the ADR guard (finding 1) is checkable as written. The scope and parallel-safety critics own the remaining line-reference accuracy and the sibling-collision statements.

```findings
[
  {
    "file": ".engineering/planning/story/front-ingress.md",
    "line": 110,
    "category": "design",
    "severity": "warning",
    "verdict": "needs-revision",
    "origin": "introduced",
    "message": "The ADR amendment and its decides edge are assigned to the unit (:110, :32-33, :328-332) and guarded by a unit acceptance line (:274-276), but the implementor does not write the planning store and the coordinator writes both at merge. The unit cannot produce or check this half. Move the guard to the coordinator's merge step, say who runs the two commands, and have the unit hand over the section text."
  },
  {
    "file": ".engineering/planning/story/front-ingress.md",
    "line": 270,
    "category": "design",
    "severity": "note",
    "verdict": "needs-revision",
    "origin": "introduced",
    "message": "The acceptance reads the 26-to-24 REFUSED_WITH_COMPONENT count and the --state conflict, both products of story:committed-events-survive-restart (:270-273, :177, :353-358), and the story edits the same RunComponent, Linking and help text. No depends_on edge records it (aep plan artifact graph shows only run-one-component and http-caller-proves-actor). Add depends_on story:committed-events-survive-restart."
  }
]
```
