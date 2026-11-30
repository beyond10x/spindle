---
format: aep.planning-md/3
id: review-result:wave53-par-r7
kind: review-result
status: active
title: Plan critic (parallel safety), round 7, on wave 53
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

I found no collision that would change the plan. Revision 6 and release/0.45.0 share no file the story's scope names.

- **Files the release touches:** `Cargo.toml`, `Cargo.lock` (only the workspace crates' versions change), `CHANGELOG.md` (it adds the `## [0.45.0]` heading), `website/docs/getting-started.md`, and in `.engineering`: `story/kpi-test-figures.md`, `story/view-filter-on-an-omitted-parameter.md`, `waves/wave-51.md` and two new records.
- **Files the story touches (cited):** `.github/workflows/ci.yml`, `.github/workflows/pages.yml`, `ess/kpi/ci.json`, `kpi/baseline/ci.json` (new), `scripts/kpi-catalogue.adversary-test.sh:62-64` and `scripts/gate-scripts.adversary-test.sh` (inferred), plus its own `.engineering` files. None of these is in the release's list.
- **`CHANGELOG.md`:** the story's one line shares this file with the release. This is the store convention and was not a finding in round 4 (`review-result/kpi-lanes-par-r4.md`). The wave-close commit puts the entries back under `[Unreleased]` after merging main, as wave 52 did in `fd112ae02`.
- **Release lock change and D11/D12:** the version bump does not change the rust-cache key, so it causes no cache miss or "not held" run. At the pinned commit `6323deb`, `src/config.ts:182-183` sets manifest versions to `0.0.0`, and `:234-236` drops lock packages that have no `source` or `checksum`, which are the workspace crates. Release runs on main can serve as warm seed runs.
- **Other branches on the story's files:** only `origin/wave/52`, which is this wave's base and holds the producers the story's `depends_on` edges point at. `origin/release/0.14.0` (one commit touching `ci.yml`) is a stale old branch. `story:kpi-release-artefact-figures`, which edits the table rows next to 62-64, is already `implemented`.
- **Table rows:** the ci rows are at lines 62-64 at a981cd904, as D9 says.

**What I read:** 1 artifact (story:kpi-ci-job-figures, revision 6 and the r5 diff, the store frontmatter at `.engineering/planning/story/kpi-ci-job-figures.md`). Commands: `git diff --stat a7d2e30e4 bddc4b568` and the diffs of the release's planning and changelog files; `aep plan artifact list` and `blocked`; `review-result/kpi-lanes-par-r4.md`; the table in `scripts/kpi-catalogue.adversary-test.sh`; a check of every remote branch ahead of main against the story's files; rust-cache's `src/config.ts` at the pinned commit (`gh api`).
- Surfaces: 1 cited, 0 inferred, 0 unplaced.
- Acceptance reads traced to a producer in the set: 0, since the set has one item. Against the release: 0 reads, so 0 edges are needed.

**What I could not establish:**
- **Missing direct edge (no effect now):** the store has no `depends_on story:kpi-test-figures`, although D9's text claims one (`kpi-ci-job-figures.md:102`). The edge exists through the build and docs stories, and the test story is already delivered, so it changes no schedule. Its wording belongs to the scope or design critic.
- **Possibly stale D12 sentence (out of my lane):** D12 says "no `main` run exists after the dependency stories". That stops being true once pull request 146 (wave/52) merges before the seed. The 20 most recent main runs would then mix Gate times from before and after wave 52. This is for the acceptance or design critic.
- **Dependency statuses:** on the wave 53 base (a981cd904), kpi-test-figures, kpi-build-figures and kpi-docs-figures still read `status: active`, because release commits mark stories `implemented`. Their work is on the base tree, so the tree satisfies the order even though the store does not show it yet.

```findings
[]
```
