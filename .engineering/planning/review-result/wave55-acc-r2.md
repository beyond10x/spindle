---
format: aep.planning-md/3
id: review-result:wave55-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 55
relations:
- reviews: story:front-ingress
revision: 1
---
approve

All three round-1 findings are fixed.

- **Slow-component case:** `a_slow_component_holds_no_other` now has the `ledger` stub hold its answer on a channel the case owns, with no timer. The case reads `desk`'s answer first and only then releases `ledger`. It names what a one-forward-at-a-time front would do: the read ends at `START_WITHIN` and the case fails. The wall-clock race is gone. (`front-ingress.md:246-251`)
- **ADR amendment:** the unit delivers the section text as an uncommitted file named in its report. `git diff --stat` against the unit's base lists no file under `.engineering/planning/`. The coordinator writes the section and the `decides: story:front-ingress` edge at the merge into `wave/55`, then runs `aep plan artifact show` and `aep plan artifact validate`. The unit's check and the coordinator's check are now separate, each with an owner and a moment. (`:308-314`, `:366-374`)
- **`GET /api/served` values:** the case now pins `served` and `reason` for `RecordVisit` and `VisitLog`, with and without a caller source. I checked the pinned text against the tree. The `reason` string matches the `REASON` constant at `crates/spindle-cli/tests/spindle-cli/caller.rs:26-27`, built from `Unserved::Ingress`'s display (`crates/spindle-ingress/src/surface.rs:392-399`) and the unproven-caller refusal (`:2332-2340`). `VisitLog` stays `served: true` because a view with no caller is refused per request, not marked unserved. That follows from the `not_granted` handling at `:2152`. The proving-front variant sends `Spindle-Proxy-Secret: <f1>`, which matches the listener's rule that a proving surface answers its console only beside the secret.

The revision introduced no new findings. The new `depends_on` relations at `:40-51` are written by the coordinator at approval, which is consistent with the rest of the story.

What I read: 1 artifact, `story:front-ingress`, round 2. I read it as a diff of `front-ingress.r2.md` against `front-ingress.md` in the scratch plan directory, plus the changed cited lines at 27f749ad8 in `surface.rs` and `caller.rs`.

What I could not establish:
- Whether `aep plan artifact body --section` is allowed on an `accepted` ADR without a status move. I am read-only, so I could not run it. The coordinator's guard will show it at merge.
- The case-time total is stated as about 2.7 s. I sum about 2.6 s from the listed times. This is inside "about" and does not change the 5 s per-case bound, so I did not count it as a finding.
- Out of my lane: nothing new.

```findings
[]
```
