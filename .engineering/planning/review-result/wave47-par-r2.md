---
format: aep.planning-md/3
id: review-result:wave47-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
approve

## Round-1 findings

1. macOS x docs-page on scripts/gate-scripts.adversary-test.sh: resolved. Both bodies name the other and state disjoint regions: macOS rewrites the pin check :167-175 and adds a section between :219 and :221 (macos-lanes-within-budget.md:71-78, :114-120); docs-page adds a section before the closing rm/summary :325-330 (docs-page-check-cached.md:61-64, :91-97). At fca2e6444 those regions are 100+ lines apart and the variables the docs-page case needs ($ci :163) are read, not edited. kpi-docs-figures now depends_on both (kpi-docs-figures.md:11,13; D7 :83-85).
2. macOS x Taskfile.yml: resolved. macOS adds one task after check:postgres:run :201-219 and edits nothing else; kpi-catalogue-specified edits :7, :11-41 and :341-383 (claimed as :336-383); both name the other (macos-lanes-within-budget.md:76-78, :121-122; kpi-catalogue-specified.md:255-257). ratchet-check, test-figures and build-figures are ordered after macOS through kpi-ratchet-check.md:11.
3. ratchet-check x macOS on ci.yml: resolved by the edge kpi-ratchet-check.md:11 and named both sides (:190-192).
4. gate-binary x release-artefact: resolved; kpi-gate-binary-figure is archived (kpi-gate-binary-figure.md:5,8) and no live story keeps an edge to it.
5. ci-job x build: resolved by kpi-ci-job-figures.md:14 and D6 :100-101 (no edit of crates/spindle-kpi or Taskfile.yml).
6. ci-job seeding after runtime and build: resolved by kpi-ci-job-figures.md:14-15 and D2 :83-88 (test-figures reached through build-figures).

## The first wave

macos-lanes-within-budget, docs-page-check-cached, kpi-catalogue-specified: no reader beside its producer; shared files are gate-scripts (macOS x docs-page) and Taskfile.yml (macOS x catalogue), each stated as disjoint regions in both bodies, plus CHANGELOG.md by store convention. docs-page x catalogue share nothing else (spindle-docs reads no ess/ file: git grep in crates/spindle-docs). `aep plan artifact waves --status draft` still places the three in waves 1, 2 and 3 because scope records whole files; the side-by-side run is the coordinator's decision and the bodies carry the regions it rests on.

Later rounds from the edges: R2 {ratchet-check}, R3 {runtime, test, release-artefact}, R4 {build, docs-figures}, R5 {ci-job}. runtime x test (Cargo.lock, kpi/baseline/test.json) and runtime x build (test.json) are unordered but named on both sides with the retake rule (kpi-runtime-figures.md:100-102, :142-143; kpi-test-figures.md:147-149; kpi-build-figures.md:129-130).

## What I read

10 live stories, kpi-gate-binary-figure (archived) and epic:kpi-ratchet at 6778c5565: the story files, `git diff fca2e6444 6778c5565`, `aep plan artifact waves --status draft`, `aep plan artifact relations`, `aep plan artifact validate` (valid), and Taskfile.yml, scripts/gate-scripts.adversary-test.sh, ci.yml at fca2e6444. Surfaces: 10 cited, 0 inferred-only, 0 unplaceable. Acceptance reads traced to a producer in the set: 18; recorded by a depends_on edge: 18 (3 of them transitive: runtime and test to catalogue via ratchet-check, ci-job to test via build).

## What I could not establish

- kpi-catalogue-specified names no place for the definition of its new task check:the_kpi_fixtures_refuse_what_they_must (only that it joins check :11-41, kpi-catalogue-specified.md:246); its bounded claim "edits :7, :11-41 and :336-383" (:257) keeps it away from macOS's insertion point, so not a finding.
- CHANGELOG.md ### Added is edited by all 10; left as the store convention.

```findings
[]
```
