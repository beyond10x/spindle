---
format: aep.planning-md/3
id: review-result:wave55-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 55
relations:
- reviews: story:front-ingress
revision: 1
---
approve

No finding changes what was drafted. The draft claims the epic's front-ingress promise and its acceptance line. It claims nothing the epic or the owner's D2 A acceptance of 2026-11-30 did not ask for.

**Promises in the parent, written down before reading the item.** The items below come from `epic:split-run` outcome and acceptance (the store prints no line numbers).
1. "one front ingress serves the whole surface, forwarding each operation to the process that accepts it" (Outcome). The draft claims this: Outcome bullets 1-3 and D1, D5, D6.
2. Acceptance: "Rally run as three `run --component` processes behind one `run --front` reaches the same `MatchState` as one `run` process after the same commands and ticks." The draft claims it. It is the case `the_front_reaches_the_accepting_component` (front-ingress.md:209-213).
3. "Needs the owner's acceptance: `story:front-ingress`". The draft records the acceptance of 2026-11-30 (front-ingress.md:3-5).
4. Every other epic promise belongs to other stories, and none of them overlaps this draft. These are the Postgres store, restart delivery, `/api/events` from the store, the state lock, cross-component view refusal, the `deploy` placement of a non-rally specification, and periodic bindings. The graph and the epic's story table assign each of them elsewhere. Several instances of one component are excluded by the epic ("Not in this epic"), and the draft repeats the exclusion (front-ingress.md:373-376).

**Items traced to the parent: 3 of 3 promises the story is meant to carry.** The other 6 or so epic promises sit under other stories, with no overlap. I found no gap, no double claim, and no reach beyond the parent.

**Reach checks.**
- The edit to `architecture-decision-record:http-caller-proof` is the owner's D2 A decision, which the brief states. The draft writes it through `aep plan artifact body --section` and `relate`, not a hand edit (front-ingress.md:110-120).
- Letting `run --component` accept the trusted-caller flags is needed for D2 and is part of the same decision.
- The documents, `status.rs` row and `CHANGELOG.md` entry are the usual accompaniment of a shipped feature.
- `story:deploy-launches-any-model` mentions no front or caller (grep found nothing), and the draft excludes `deploy` launching a front (front-ingress.md:347-349, 373-376). That keeps the two from claiming one outcome.
- `story:cross-component-view-refused` depends on the front and claims only the refusal read through it, so the two do not double-claim.

**Narrowing check.** The old store body said the front serves "the console routes". The new draft narrows them in D4 to `/api/model` and `/api/served`, with every other console route answering `501`. It names gathering as "Not in this story" (front-ingress.md:373). That narrowing is stated, not silent, and the epic's wording is "each operation", not console gathering. It is not a gap.

**What I could not establish.**
- The draft's tree line references were not checked. That belongs to the acceptance and design critics, so it is out of my lane.
- The store copy of `story:front-ingress` is revision 4. It still names `forward.rs` in `spindle-ingress` and the title "whole surface". The coordinator replaces it with this body, so I judged the file. The epic's story table and "Needs the owner's acceptance" section (`.engineering/planning/epic/split-run.md`) still show the acceptance as pending. That is a store-bookkeeping matter for the coordinator, not a defect in the story, and it does not set my verdict.

Files read, all outside the tree except the draft:
- `<local path>`
- `<local path>`

I read epic, ADR and related stories with `aep plan artifact show` and `graph` run in `<local path>`. That is 5 artifacts plus the draft.

```findings
[]
```
