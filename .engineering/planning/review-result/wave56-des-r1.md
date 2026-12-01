---
format: aep.planning-md/3
id: review-result:wave56-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 56
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
approve

The set is one story, `story:cross-component-view-refused`, so most of the five defects have nothing to attach to.

1. **Set read.** I read the whole story body at `.engineering/planning/story/cross-component-view-refused.md` and the epic relations. I checked it against the tree at 8054cd589.
2. **Edges and vocabulary.** `aep plan artifact relations` gives `depends_on` as "needs something else first" and `decomposes` as "breaks a larger artifact into smaller work".
3. **Edges walked.** I walked 6 outgoing edges from the story: `serves vision:spindle`, `decomposes epic:split-run`, and `depends_on` to `story:run-one-component`, `story:front-ingress` and `story:view-paging`. All of these point outside the set.
   - The story has no incoming edges in the graph, so no cycle can pass through it.
   - There is no chain, because the set is one item.
   - `aep plan artifact validate` reports `valid`. It also lists review-result bookkeeping notices, which are not mine.
4. **Acceptance reads traced to a producer.**
   - Four reads trace to a producer other than the story itself, and `depends_on` records all four.
     - The `split_component` and `listening` helpers in `front.rs` come from `story:front-ingress`. The story's `depends_on` names it, and the Scope section lists the helper visibility change.
     - `Surface::reaching` and `Reaching` come from `story:cross-component-related-reads`, which is already delivered. The story names it as its precedent, and the type is in the tree at `surface.rs:1367-1416`.
     - The `access.grants.Grants` view and `split_host` come from the existing `cross-component-reads` fixture and `cross_component_reads.rs:111-120`. Both exist in the tree.
     - The paging and `Host::component` behaviour comes from `story:view-paging` and `story:run-one-component`.
   - The `split-view` fixture and the new test modules are produced by this story and read by its own cases, so no sibling is involved. The ingress case reads the fixture from the CLI crate's directory. Existing ingress tests already read fixtures from other crates, for example `adversary_w31_u8.rs:64` and `:165`.
5. **Shape.**
   - **Split abstraction.** None. The host check (`reads_reaching`, `row_of`, `list_of`, `Reader::list_of`) and the surface check (`route()`) are two callers of one function in the same story. D1 A puts both halves in one item, which keeps the seam inside the story where one acceptance can exercise it. The host cases and the surface and CLI cases check the same refusal text.
   - **Horizontal slice.** No. The cut is vertical, from refusal to surface to the start lines of `run --component` and `run --front` to `admit`, and it ends in black-box CLI cases. Neither of the two things that look like layers is a slice: the host change is demonstrable alone through the host cases, and the front change needs no new forwarding.
   - **Hidden dependency.** None found. The story names `story:front-ingress` as `depends_on`, with the store status lag (`active` until release) stated in its Relations section.

Out of my lane:
- Whether the unverified second case, a view whose source another component owns, is covered by an acceptance line belongs to `plan-critic-acceptance` and scope.
- D3 A also prints not-served commands and refused outcomes for a component, which the Outcome does not ask for. Whether that is in scope is a scope-critic question.
- The collision rows for `story:component-process-observe` (`component.rs`) and any unit that edits `route()` belong to parallel safety.

```findings
[]
```
