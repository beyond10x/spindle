---
format: aep.planning-md/3
id: review-result:wave52-des-r5
kind: review-result
status: active
title: Plan critic (design), round 5, on wave 52
relations:
- reviews: story:kpi-build-figures
- reviews: story:kpi-docs-figures
revision: 1
---
approve

**What I read:** 2 artifacts at revision 5, compared line by line with revision 4, plus the 2 scoper reports, the critic rubric and `story:kpi-ci-job-figures`. Commands run: `aep plan artifact relations`, `aep plan artifact graph` (the edges touching the set, review and decision edges left out), `aep plan artifact show story:kpi-ci-job-figures` and `aep plan artifact validate`. Validate printed `valid`; its warnings are only old `review-result` records with no recorded outcome. Files read in the tree at 8b0a42925:
- `Taskfile.yml` lines 10-50, 85-130 and 510-560
- `.github/workflows/pages.yml` lines 17-64
- `scripts/kpi-catalogue.adversary-test.sh` lines 50-91
- the readers that skip `--no-run` lines, near line 255 of `scripts/gate-scripts.adversary-test.sh`
- the `spindle-kpi` calls in `release.yml` and the `KPI_AGAINST` line in `ci.yml`

**Edges:** I walked 22 `depends_on`, `decomposes` and `informed_by` edges, including ones outside the set: `story:kpi-ratchet-check` → `story:kpi-catalogue-specified` and `story:macos-lanes-within-budget`, and `story:kpi-ci-job-figures` → both stories. There is no cycle. The two stories have no edge between them and need none. Each depends on its producers (`story:kpi-ratchet-check` and `story:kpi-test-figures`; for docs also `story:docs-page-check-cached` and `story:macos-lanes-within-budget`), so the set is not a chain that forces one order.

**Acceptance reads:** I traced 16 to the item that produces them. Every one is covered by a `depends_on` edge, directly or through `story:kpi-ratchet-check` → `story:kpi-catalogue-specified`. Neither story's acceptance reads anything the other produces.

**What revision 5 changed, through the design lens:**
- **Build D1:** the build step now does `rm -f` and sets its own `WITHIN_RECORD` file, the same pattern as the test step at `Taskfile.yml:102-104`. The task-wide `WITHIN_RECORD` at `Taskfile.yml:96` stays owned by `story:kpi-test-figures`. Neither story holds half of the other's figure.
- **Docs D3a:** the record files go under `${{ runner.temp }}/kpi/`, matching how `release.yml` (lines 706-712) records its own figures.
- **Docs D5 and D6:** the check is held to the docs lane, so the docs job's wall figure (`ci.docs.wall_ms`) stays with `story:kpi-ci-job-figures`. That story's depends_on edges to both stories cover it.
- **Shared table:** in `scripts/kpi-catalogue.adversary-test.sh`, each lane's lines belong to its own story: line 59 to build, 74-75 to docs, 62-64 to ci-job, 56-58 to test. That is legitimate sharing of one file, not one abstraction split across two stories.

**What I could not establish:**
- **The build story's new guard (parallel safety and acceptance, not my lane):** the line at `kpi-build-figures.md:98-99` lets the guard case go in `check:within_fails_over_its_bound` or in an adversary script it does not name. If the implementor picks `scripts/gate-scripts.adversary-test.sh`, then both wave-52 stories edit that file, and the build story's Scope (lines 116-153) does not list it.
- **Stale results in the docs job (acceptance or security, not my lane):** the `record` steps write to the default `target/kpi/measured/`, and the Rust cache at `pages.yml:39` restores `target/`. D3a moves only the `WITHIN_RECORD` timing files out of `target/`, not those results. I am assuming `spindle-kpi check` refuses results from another run, which `kpi:take`'s description says; I did not check `check` itself.

```findings
[]
```
