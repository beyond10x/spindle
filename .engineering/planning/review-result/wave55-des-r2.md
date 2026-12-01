---
format: aep.planning-md/3
id: review-result:wave55-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 55
relations:
- reviews: story:front-ingress
revision: 1
---
approve

Both round 1 findings are closed, and the revision introduces nothing new in my lane. I re-read `front-ingress.md` against `front-ingress.r2.md` and checked the store.

1. **The ADR amendment (was finding 1): closed.**
   - The unit no longer touches the planning store. It delivers the section text as an uncommitted file named in its report (D2, and the Outcome bullet at `:32-34`).
   - The coordinator writes the section and the `decides: story:front-ingress` edge at the merge into `wave/55`. The coordinator also runs `show` and `validate` there.
   - The acceptance now separates the unit's deliverable from the coordinator's guard. The deliverable is checked by `git diff --stat` listing no file under `.engineering/planning/`.
   - The seam is now clean: the unit produces text and the coordinator owns the store half.

2. **The missing edge (was finding 2): closed in the body.**
   - The body names `depends_on story:committed-events-survive-restart` with its reason (`RunComponent`, `Linking` and the `--component` help). The coordinator writes it into the store at approval.
   - The store still lacks the edge, because the graph shows only the `run-one-component` and `http-caller-proves-actor` edges. That is expected before approval, so the write must happen.

3. **`depends_on story:test-step-headroom`: grounded.**
   - Its scope lists `listener.rs`, `surface.rs`, `component.rs` and `run_component.rs`. These are the `Limits`, settle-bound and test files this story edits, so the edge is a real order constraint.
   - Neither new edge creates a cycle. `story:committed-events-survive-restart` and `story:test-step-headroom` depend on neither `story:front-ingress` nor anything downstream of it.
   - A pre-existing `story:front-ingress` edge was walked again and nothing points back. Both stories are `active` in the store (wave 54).

4. **Rewritten `a_slow_component_holds_no_other` and the `/api/served` expectations: no shape issue.**
   - The slow-component case holds the stub on a channel the case owns, with no timer. Under the old serial design it would fail at the `START_WITHIN` bound.
   - The `served` and `reason` values are the acceptance critic's to judge.

The edge write at approval is a coordinator step, not a defect.

```findings
[]
```
