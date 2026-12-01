---
format: aep.planning-md/3
id: review-result:wave56-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 56
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
approve

Round 2 fixes the round-1 finding.

- **Round-1 finding:** D3 now prints only the refused-view lines (`Unserved::Host` routes whose operation is a view), with the reasoning in D3. The component's start lines no longer widen to not-served commands and refused outcomes. "Not in this story" lists "The other `not served` lines on a component's start (D3 B)". `a_view_across_processes_is_named_at_start` asserts exactly two lines and no other `not served` line.
- **New material:** the `split-view` fixture, the `LiveGrants` filter-path view, `Holders` and the guard cases are all traceable to the epic's "a view whose answer needs a store in another process" (`.engineering/planning/epic/split-run.md:28`, `:94`). The story's Outcome names the related-field and filter-path forms. Nothing new reaches past the epic, and `:107` (views joined across processes) is still left out.
- **Source-owned-elsewhere case:** the Outcome still promises refusal "through its source or through a reference". Only the reference branch has a case. D4 now says "Not covered by a case: a view whose source another component owns" and Confidence marks it Low, so the drafter named the omission and it is not a gap.
- **Round-1 closing items:** `admit --component` and the front's `/api/served` naming the view are still tied to acceptance cases, and still read as consequences of "refused by name". `view.rs` is now read-only in Scope, which I left as the story states it.

I read the diff of the round-1 copy against the revised body, plus the revised D3 and D4 and the Scope and Acceptance sections. I re-used my round-1 reading of the epic (4 promises, 4 traced) and did not re-verify the new line citations in this round (they are not scope matters).

Out of lane: the new `Before the change` claims in the host and CLI cases belong to the acceptance critic.

```findings
[]
```
