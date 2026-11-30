---
format: aep.planning-md/3
id: review-result:wave54-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:kpi-take-refuses-an-empty-measurement
- reviews: story:committed-events-survive-restart
revision: 1
---
approve

Both round-1 findings are fixed in the revised bodies. I found nothing new that changes the design.

- **Finding 1, which commit the step time is measured on:** this is fixed. D4 (`test-step-headroom.md:198-209`) and the acceptance (`:252-254`) now measure the 20 Gate attempts on the wave 54 integration commit, with `committed-events-survive-restart`'s cases included. D4 says no `depends_on` edge is needed. That is consistent with D5 (`:212`): headroom's code merges first, and its measurement and KPI seed are read afterwards. `committed-events-survive-restart.md:244-246` says the same from its side.
- **Finding 2, building the fixture once under concurrency:** this is fixed. D3 (`test-step-headroom.md:182-193`) names `flock`, a temporary directory, an atomic rename and a rebuild on a key mismatch. It keeps `.config/nextest.toml` unchanged. The acceptance case (`:239-247`) starts 8 child processes at once and expects exactly one build line.
- **Revision-introduced changes:**
  - `committed-events-survive-restart.md` uses `--link-within`, which already exists (`cli.rs:347`, `:1344`), and adds no run flag.
  - `test-step-headroom.md` adds no run flag, so its settings and fields add no collision with `cli.rs` or `REFUSED_WITH_COMPONENT`.
  - I found no cycle. The three stories still have no edges between them.

**What I read:** the two revised bodies in full, `diff` against the two `*.r1.md` copies, and `kpi-take-refuses-an-empty-measurement.md` and `front-ingress.md` unchanged from round 1. Round-1 graph and validate results still apply, since the store edges were not touched. I confirmed `--link-within`, `settle_remote` and `settle_links` exist at 33363af34.

**What I could not establish:**
- **Stale claims in `committed-events-survive-restart.md` (not my lane, so they do not set the verdict; scope or parallel-safety):**
  - Its Scope still says headroom edits `cli.rs` near `:1326` for a body-read option (`:355-358` area, the `RunComponent` conflicts bullet).
  - It says the `REFUSED_WITH_COMPONENT` length depends on "headroom's and this story's removals".
  - `test-step-headroom.md:152-153`, `:261-263` say headroom touches neither `cli.rs` nor `REFUSED_WITH_COMPONENT`. The `committed-events-survive-restart` text should be corrected, and the removal should name `front-ingress` instead, if it joins.
- **Stories not yet merged:** headroom's acceptance can only be read after every wave-54 unit is merged, and `front-ingress` is not in the set. If it joins the wave, the 90 s read includes its 19 cases. D4 covers this by wording but names no `front-ingress` expectation.
- **Not checked:** whether `settle_within` has to be declared in `ess/` first, and whether the `[http.<name>]` fields change `ess/` and so the fixture digest. Headroom marks both as inferred.

```findings
[]
```
