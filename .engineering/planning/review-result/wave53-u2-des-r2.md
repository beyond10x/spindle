---
format: aep.planning-md/3
id: review-result:wave53-u2-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

Both of my round 1 findings are fixed, and I found nothing new in the shape of the set.

- **Finding 1 (no `depends_on` edge to U1): fixed.**
  - Line 23 of the band story now names `depends_on story:kpi-ci-job-figures`.
  - D6 option A (lines 221-248) bases the order on that edge and drops option B, running beside U1 "ordered only by the branch point". Its reason is the one I gave: "two items would own one baseline entry."
  - All 4 acceptance reads of U1's output are now covered by the edge: the `ci.json` spreads at lines 294-296, the macOS and docs check steps at lines 304-306, rows 62-64 of the catalogue table, and `kpi-ci-span.sh` at line 199.
- **Finding 2 (both stories seeded `ci.docs.wall_ms`): fixed.**
  - U1's revision 8 removes the 5-attempt re-seed of the Gate and Build documentation from D12 (`kpi-ci-job-figures.md:134-144`) and from its acceptance (`:177-180`), and hands both entries to the band story.
  - The band story claims them in Outcome lines 18-19 and D4 lines 192-201.
  - No "5 attempts" seed is left in U1: the only match, at `:141`, is the sentence that hands it over.
  - Each entry now has one owner.
- **Changes in revision 2 that I checked:**
  - **`CHANGELOG.md`:** the band story now also edits U1's "provisionally" sentence at `CHANGELOG.md:35-37` (D6, lines 237-239). That is a new shared surface, but it falls under the same edge, and U1 hands the provisional seed over. So it is not half a design split across two stories.
  - **`reband` and `authorized_by`:** `reband` writing `authorized_by` (D4, lines 182-189) closes the gap I raised outside my lane in round 1. The case at lines 272-279 now checks it.
  - **Approval record:** D5 depends on `approval-record:wave53-approval` being amended to name this story. That record is outside the set, so it is not a design defect.

What I read: the band story diff from revision 1 to 2, U1's diff from revision 7 to 8, a search of U1's revision 8 for any remaining 5-attempt or re-run seed text, U1's D2 at `:62-69`, and `CHANGELOG.md:30-37` at 18336e24e.

What I could not establish:
- Out of my lane (acceptance and the rule that the local gate equals the forge): the new `check` case at lines 281-289 uses the files of 18336e24e (`git show 18336e24e:…`). If the test runs `git show` while it runs, it fails in a CI checkout that is too shallow to hold that commit. If those files are copied into the test as fixtures, it does not. The body does not say which.
- Out of my lane (scope): the amendment of `approval-record:wave53-approval` that D5 needs has not been made yet. `aep plan artifact show approval-record:wave53-approval` still shows revision 2, which decides only U1.

```findings
[]
```
