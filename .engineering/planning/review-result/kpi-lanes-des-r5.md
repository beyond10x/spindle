---
format: aep.planning-md/3
id: review-result:kpi-lanes-des-r5
kind: review-result
status: active
title: Plan critic (design), round 5, on the KPI lane stories
relations:
- reviews: story:kpi-runtime-figures
- reviews: story:kpi-test-figures
- reviews: story:kpi-build-figures
- reviews: story:kpi-ci-job-figures
- reviews: story:kpi-docs-figures
- reviews: story:kpi-release-artefact-figures
revision: 1
---
approve

Both round-4 findings on `kpi-release-artefact-figures` are resolved in the round-5 file; checked by reading it.

- **D8 versus D5 (was blocker):** resolved. D8 now skips only when `crates/spindle-kpi/Cargo.toml` is missing (kpi-release-artefact-figures.md:103-108). With the crate present and the baseline missing, it builds, records all nine figures, uploads `kpi-measured`, and the check prints "not held" and passes (:108-111). That matches D5 (:87-94) and the acceptance at :189-190. An adversary case covers a job that skips record and upload when only the baseline is missing (:175-176). The pre-story backfill case is kept (:179-181).
- **D11 generality (was warning):** resolved. Main's baseline replaces the tag's copy only on a backfill dispatched with the new boolean input `baseline_from_main` (default `false`). Every other backfill, every tag push and every pull request reads the checked-out file (:117-122). The D8 guard tests the tag's own tree (:122-123), so a backfill of an earlier tag holds its sizes against its own baseline. Adversary cases run both ways: no read from `$GITHUB_SHA` with the input, and a read from it without the input (:176-178).

Nothing new from these edits. The new `workflow_dispatch` input falls under the existing `release.yml` scope line, so no scope change is needed.

I read the story at `<local path>`, lines 84-203, and judged against my round-4 verdict. The round-4 reading of the other five lane stories stands unchanged.

Not established: out of lane (acceptance), D11 still does not say which run the red tag's values are taken from for the take-in. This is the same note as in round 4 and does not set the verdict.

```findings
[]
```
