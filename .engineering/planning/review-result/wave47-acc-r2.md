---
format: aep.planning-md/3
id: review-result:wave47-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision (acceptance critic, round 2, at 6778c5565)

- warning, story:kpi-release-artefact-figures:121: the acceptance requires the PR's `kpi` job to compare all nine figures, but D4 puts the image size into the `image-checked-<target>` artifact, recorded and uploaded only when `github.event_name != 'pull_request'` (release.yml:574, :582); the `image` job does run on a PR (release.yml:492), so `release-image` has no image figures and fails `missing`.

Round 1 resolved: ci-job D2 seeds in its own PR (:78-90, acceptance :121-125); macos acceptance fails on a differing test set (:90-95), no doctests in the 8 packages; ratchet-check `stale` rule (:57-58, D6 :119-122) with red and green cases (:150-152).

Not established / outside lane:
- whether `check` prints `worse` for a measurement also `stale` (release scratch case :124-126 runs on the workstation against CI measurements).
- whether rust-cache restores target/kpi/measured/ in macOS and docs jobs (stale covers it).
- release D5 says the first PR run fails `missing`, but a lane without baseline is "not held" and passes (kpi-ratchet-check :44-46).
- `task kpi:take` reads local target/kpi/measured/, while those measurements exist only on CI.
- CI wall bands seeded from main step times that lack the new last step (builds and runs spindle-kpi).
