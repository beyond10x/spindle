---
format: aep.planning-md/3
id: review-result:wave56-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 56
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
needs-revision

- `story:cross-component-view-refused` — D3 A has `run --component` print every line of `Surface::report`, so every component also starts printing not-served commands and refused-outcome lines. Neither the epic nor the story's Outcome asks for that, and no Acceptance case claims it. The story calls it new for a component. Either print only the view lines (D3 B, which is narrower than the epic, so it needs the reasoning written down) or add an Acceptance case for the command lines — `.engineering/planning/story/cross-component-view-refused.md:156-164`

**Promises and coverage.** I extracted 4 promises from the epic and traced 4 to items.
- Outcome line "A view whose answer needs a store in another process is refused with a named refusal" (`.engineering/planning/epic/split-run.md:28`) is claimed by Outcome bullets 1-2 and the host cases.
- The acceptance line "A view that reads another process's store answers `501` with its named refusal" (`split-run.md:94`) is claimed by `the_refused_view_answers_501` and `the_front_passes_the_refusal_on`.
- The exclusion "Views joined across processes: refused, not served" (`split-run.md:107`) is respected, and the story's "Not in this story" repeats it.
- The outcome that one front forwards each operation to the process that accepts it (`split-run.md:14-16`) is honoured: the front forwards unchanged and relays the 501.

No other store story claims this outcome. `story:cross-component-related-reads` covers commands only, and `story:front-ingress` is delivered and does not claim the view refusal (`wave55-sco-r1.md:28`). No promise is silently narrowed, and the story does not touch what the epic excludes.

**What I read.** 1 epic, 1 story body (the plan file) with its store copy, 3 neighbouring stories and 3 wave-55 review results. I ran `aep plan artifact show` and `graph`, grepped the tree at 8054cd589, and read `surface.rs`, `supported.rs`, `component.rs` and `main.rs`. The epic citations `:28`, `:94` and `:107` check out.

**What I could not establish.**
- Whether the story's second case, a view whose source another component owns, can occur. The story names it unverified and low-confidence, so I did not count it as a gap.
- Reach, judged acceptable: the front's `GET /api/served` rows and `admit --component` naming the view follow from "refused by name" and are tied to Acceptance cases. They are not in the epic's text, so I am recording them here, not as findings.
- Out of lane (acceptance): the Outcome promises refusal "through its source or through a reference" (story line 9), but every case uses a reference. No case covers the source branch, which the story admits it has not verified.
- Out of lane (acceptance): the story's `view.rs` is read-only, while `view-paging.md:145` and the store draft's scope expect an edit there.

```findings
[{"file":".engineering/planning/story/cross-component-view-refused.md","line":156,"category":"scope","severity":"warning","verdict":"needs-revision","origin":"introduced","message":"D3 A makes run --component print every line of Surface::report, so a component also prints not-served commands and refused outcomes; neither the epic (split-run.md:28, :94) nor the Outcome asks for it and no Acceptance case claims it. Print only the view lines (D3 B), or claim the command lines with a case."}]
```
