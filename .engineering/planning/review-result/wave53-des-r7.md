---
format: aep.planning-md/3
id: review-result:wave53-des-r7
kind: review-result
status: active
title: Plan critic (design), round 7, on wave 53
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

**What I read:** the one story in the set (revision 6 in scratch, the full diff against revision 5, and the store body, which is still revision 5 at store revision 8); `aep plan artifact relations`; `aep plan artifact graph` (8 edges out of the story and 12 `depends_on` edges among its dependencies, so I walked outside the set; no edge points back at the story, so there is no cycle); `aep plan artifact validate` (`valid`, only stale review-result notices). At a981cd904 I checked `ci.yml`, `pages.yml`, `gate-scripts.adversary-test.sh` (`macos_faults` at :328-410, `pages_departures` at :661-, `pages_kpi_departures` at :935-), `kpi-catalogue.adversary-test.sh` (:55-110), `Taskfile.yml` (:555-600) and `ess/kpi/ci.json`.

I traced 7 acceptance reads to their producers. 5 have a direct edge: ratchet-check, docs-figures, build-figures, docs-page-check-cached and macos-lanes. 2 are only transitive, both through implemented or delivered stories: catalogue-specified via ratchet-check, and test-figures via build-figures and docs-figures. `approval-record:wave53-approval` comes from outside the set.

The changes in revision 6 do not break the story's shape:
- **D10:** the docs wall step sits after "Hold the docs figures", so `--lane docs` never sees the `ci.docs.wall_ms` record (`pages.yml:71-73`).
- **D11:** `id: cache` sets no `with:` input, which `pages_departures` checks (`gate-scripts.adversary-test.sh:667`, `:729`).
- **D14:** the new macOS step adds no `cargo test` and no job-level `if:`, so `macos_faults` passes.
- **No split abstraction:** the story is one item that can be shown working end to end.

**What I could not establish:**
- **The store is behind (outside my lane, scope or parallel safety).** D9 at `plan/kpi-ci-job-figures.md:102` says `depends_on` on test, build and docs. The store has no direct edge to `story:kpi-test-figures`: the order still holds through build-figures and docs-figures, but the body and the graph disagree. The store's scope list also leaves out `scripts/kpi-catalogue.adversary-test.sh`, which D9 and the scope section name.
- **Acceptance lane:** the stub-`cargo` case in the acceptance expects all three wall steps to call `cargo run -q --locked -p spindle-kpi`. D14 states that command for macOS only.
- **Acceptance or scope lane:** D12 seeds the Gate from `main` runs that lack wave 52's added `task check` work. The plan does not say what happens if the pull request's Gate value is worse than that band. D13 covers only the improved direction.
- **A stale sentence (prose, not shape):** `ess/domains/kpi-ci.yaml:5` still says "recorded in its last step" after D10. D8 keeps this story off ESS sources.
- **Unverified (D11):** what `cache-hit` reports on a pull request that restores main's cache. The plan already leaves this to the implementor.

```findings
[]
```
