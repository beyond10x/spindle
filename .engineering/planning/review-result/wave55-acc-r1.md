---
format: aep.planning-md/3
id: review-result:wave55-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 55
relations:
- reviews: story:front-ingress
revision: 1
---
needs-revision

- story:front-ingress — `a_slow_component_holds_no_other` asserts "answered within 0.5 s" against a 1 s hold. That is a wall-clock race on a shared, loaded host, so the same case can pass and then fail. Name a deterministic check instead: the stub holds until the case releases it, and the case shows the `desk` answer arrived before the release. — `<local path>`
- story:front-ingress — The ADR guard has no owner or moment. The story says "the unit amends" the ADR (`:110-114`). Scope says the wave's store writer runs the two commands at merge (`:328-332`). The brief says the implementor does not write the store. So the implementor's report cannot show the guard before merge. The acceptance should say who runs the two commands and when, and that the guard is read after that write. — `…/plan/front-ingress.md:274-276`
- story:front-ingress — `the_front_answers_the_model_and_served_routes` checks `GET /api/served` only as "lists every command and view of `desk` and `ledger`". It names no `served` or `reason` values and no caller source for the run. `console::served` emits a `served` flag per route (`crates/spindle-ingress/src/console.rs:545-570`). The front uses a non-`reaching` surface (`front-ingress.md:186-189`), so a case can pass while `RecordVisit` shows `served: false` or `true` for the wrong reason. Pin the expected `served` value of `RecordVisit` and `VisitLog`, with and without a caller source. — `…/plan/front-ingress.md:263-265`

What I read: 1 artifact, `story:front-ingress`, the draft body at the path given in the brief. I also read the store's older copy (`aep plan artifact show story:front-ingress`), the `story` lifecycle and `aep plan artifact kinds`. In the tree at 27f749ad8 I checked the epic acceptance and outcome lines, the ADR frontmatter and Decision, `REFUSED_WITH_COMPONENT` (26 entries) and the `Guard`. I also checked `answered_as`, the 403 "not granted" shapes, `console::model` and `console::served`, the `Desk` stub in `http_cause.rs`, and the fixture directory. I summed the planned case times to 3.56 s over 18 cases, which matches the story's claim of about 3.6 s.

What I could not establish:
- Whether `aep plan artifact body --section` on an `accepted` ADR is allowed without a status move. I could not run it, as I am read-only.
- The 47.8 s local step time is not in the store or tree I could search. The 0.13 CI ratio is in `kpi-sampled-band-holds-runner-spread.md:165`.
- Gaps I did not count as findings: no case for a malformed `SPINDLE_INGRESS_OF_*` value (D1), for `--console off` giving `404` (D4), or for the listener's `504` (D5). Each is either existing behaviour or a missing case, not an unobservable acceptance.
- Out of my lane: the new `Exchange` methods and where the front shares code with `serve.rs` (design and parallel-safety). The `Surface::reaching` versus non-`reaching` routing choice (D8) is also design.

```findings
- file: <local path>
  line: 229
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "a_slow_component_holds_no_other asserts the desk answer arrives within 0.5 s of a 1 s hold, a wall-clock race that can pass and fail on the same code under load; name a deterministic check (the stub holds until released, and the desk answer is seen before the release)"
- file: <local path>
  line: 274
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the ADR amendment guard names no owner or moment: D2 says the unit writes it (:110-114), Scope says the wave's store writer does at merge (:328-332), and the implementor does not write the store, so the implementor's report cannot show it; say who runs the two commands and that the guard is read after that write"
- file: <local path>
  line: 263
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the_front_answers_the_model_and_served_routes checks GET /api/served only as 'lists every command and view of desk and ledger', naming no served or reason values and no caller source, though the front's non-reaching surface can change which routes are served; pin the expected served value of RecordVisit and VisitLog with and without a caller source"
```
