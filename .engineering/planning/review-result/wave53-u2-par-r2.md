---
format: aep.planning-md/3
id: review-result:wave53-u2-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
revision: 1
---
needs-revision

Revision 2 fixes all five of my round-1 findings. It adds one new defect: the `ci.docs.wall_ms` seed now comes from re-runs of one documentation run on pull request 149, and pushes to `wave/53` can cancel those re-runs.

**The new finding (warning):** the 20 seed attempts are re-runs of documentation run 46411284374, which started from 18336e24e and is still in progress. `pages.yml` puts every run of the PR in one concurrency group, `docs-build-${{ github.ref }}` with `cancel-in-progress: false`. In such a group only one run is active and one waits; a newer waiting run cancels the older one. Two pushes are due while the re-runs are collected:
- this story's own merge into `wave/53`, which its Gate-attempt acceptance needs;
- the coordinator's merge of `main` with 0.46.0.

Each push starts a run in that group, so it can cancel a waiting seed attempt, or a seed attempt can cancel the push's run. The body orders neither push against the collection. The surface is cited; the cancel rule is inferred from GitHub's documented behaviour, not seen on a run. Two fixes:
- **Ordering:** no push to `wave/53` until the 20 attempts are recorded.
- **Split:** the collection counts only completed attempts with a span, and the report names any cancelled attempt.

Citations: plan :197-201 and :307-309; `pages.yml:12-14`; `gh run view 46411284374` (in progress, attempt 1, head 18336e24e).

**Round-1 findings, each fixed:**
1. The seed clash with U1 (blocker) is fixed. U1's revision 8 drops its D12 re-seed and hands both entries to this story. D6 records option B as not taken, because two stories would own one baseline entry (plan :221-248; `kpi-ci-job-figures.md` revision 8, D12).
2. The missing shared files are fixed. D6 now lists `CHANGELOG.md:35-37` and `AGENTS.md:43`, against U1's `:227-235`.
3. The clash with release 0.46.0 in `CHANGELOG.md` is fixed. D6 names the release's heading and makes it the coordinator's fixup at merge.
4. The release's effect on the cache key is fixed. I read rust-cache at 6323deb `src/config.ts` and the claim holds:
   - lines 182-183 set each workspace member's version to 0.0.0;
   - lines 234-236 keep only lock packages that have a source or checksum;
   - the root manifest is not a workspace member, so its version is not hashed.

   The key does not change with the release. The body's label "critic's reading, not read for this draft" can become "cited".
5. The missing order on U1 is fixed. The body now has `Relations: … depends_on story:kpi-ci-job-figures` (:23).

**What I read:**
- the diffs from r1 to r2 of this story and from r7 to r8 of U1;
- `CHANGELOG.md:29-38` and the concurrency blocks of `pages.yml` and `ci.yml`;
- rust-cache `config.ts` at 6323deb, via `gh api`;
- `gh run view 46411284374`.

Surfaces: 1 story placed with cited surfaces, the new-test placement inferred, 0 unplaced. 5 acceptance reads are traced to a producer; 4 are covered by the `depends_on` edge to U1. The fifth (the seed attempts) comes from the coordinator's re-run script, which is not a story in the set.

**What I could not establish:**
- Whether the coordinator's re-run script waits for, or retries, a cancelled attempt.
- Out of my lane: U1's acceptance check "On the pull request's last run" now runs after this story has rewritten the bands of `kpi/baseline/ci.json`. That belongs to the acceptance critic.

```findings
- file: <local path>
  line: 197
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "The ci.docs.wall_ms seed is collected as re-runs of run 46411284374 in pages.yml's concurrency group docs-build-${{ github.ref }} (pages.yml:12-14, cancel-in-progress false), and the body does not order this story's own push to wave/53 or the coordinator's merge of main with 0.46.0 against that collection, so either can cancel a waiting seed attempt or be cancelled by one (inferred: the cancel rule is GitHub's documented behaviour, not observed on a run)"
```
