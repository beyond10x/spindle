---
format: aep.planning-md/3
id: review-result:wave57-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
approve

Both round 1 findings are fixed, and the revision adds no new seam between items.

- **Finding 1 (one recorder for the decider and the listener):** fixed. D6 A now builds one surface in `admit`: the ingress's surface for a networked component, otherwise the observe-only surface of D2. Its recorder goes to `deciding`, and `link` binds that same surface. The changed lines are component-process-observe.md:223-234 and :497-503. The new case `a_component_without_an_ingress_counts_its_external_answers` (:385-390) runs on `audit`, which is `reached_by: in_process` (crates/spindle-cli/tests/fixtures/adversary-served-cascade/system.yaml:32).
- **Finding 2 (missing edge from story:trace-crosses-processes):** fixed once you record `story:trace-crosses-processes depends_on story:component-process-observe` at approval, as you said you would. The body names the edge at :51-52 and :559-562.

**What I read:**
- The diff of round 1 against round 2, and story:admission-durations (implemented).
- `rg` across the store for any other claim on admission timing. Only story:admission-durations has one, and it is implemented, so D8 duplicates no open item.
- The components of `adversary-served-cascade`.
- No new edge leads back to this story, so there is no cycle. I traced 2 new acceptance reads: the `adversary-served-cascade` fixture and `admission_durations.rs`. Both already exist in the tree, so neither needs an edge.

**What I could not establish:**
- Until you record it, the store still has no `depends_on` edge from story:trace-crosses-processes to this story.
- Out of my lane: D6 builds the surface in `admit`, before the reach checks in `run`. So for a networked component started without `SPINDLE_SETTING_INGRESS`, the `not served` lines may now print before that check exits 1. That is an order change, not a defect of the set.
- Not a finding: D8 changes `open_component`, which `play --component` also uses. The body says this at :504-505.

```findings
[]
```
