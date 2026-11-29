---
format: aep.planning-md/3
id: review-result:wave47-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision

story:kpi-ci-job-figures — the acceptance requires `kpi/baseline.json` to hold the three wall figures and each job to pass its comparison on the pull request, but D2 sets those values only from at least 5 `main` runs of the step this story adds, so on the pull request the baseline has no such figure and `spindle-kpi check` fails `missing` on the measured value (story:kpi-ratchet-check :26) — .engineering/planning/story/kpi-ci-job-figures.md:87
story:macos-lanes-within-budget — the acceptance reports a difference between the tests the nextest run executes and the tests the four `cargo test` lines passed instead of failing on it, so the Outcome sentence "It runs the same tests the four `cargo test` lines run today" (:19-20) can be false on an accepted story — .engineering/planning/story/macos-lanes-within-budget.md:65
story:kpi-ratchet-check — the acceptance has no case where a measurements file left in `target/kpi/measured/` by an earlier run or another commit is refused, so the `missing` rule reads the same when this run wrote a figure as when a stale file still holds it, though the measurements carry the commit (story:kpi-catalogue-specified :29) — .engineering/planning/story/kpi-ratchet-check.md:91

Read: epic:kpi-ratchet and 11 of 11 given stories in full (cat -n of each file under .engineering/planning/story/ at fca2e6444, `aep plan artifact show epic:kpi-ratchet`), `aep plan artifact kinds`, `aep plan artifact lifecycle story`, `aep plan artifact validate` (exit 0, nothing on these ids), three implemented stories for the acceptance convention, and the tree lines the acceptances name: Taskfile.yml:11-100 (every named task exists), .config/nextest.toml:1-5, scripts/within.sh, ci.yml:24-30 and :231-272, pages.yml:20-56, release.yml:1-30 and job list, gate-scripts.adversary-test.sh:160-182, sqlite.rs:3403/3421, host.rs:2181/2240/2390, telemetry kernel.rs:53, website/ux/core/ratchet.test.ts:41.

Could not establish:
- Whether ESS 0.99.2 turns `percent >= 0` / `absolute >= 0` on optional fields into a schema `minimum`; observe.yaml invariants do produce `minimum` on required fields. If not, the invalid-fixture task of story:kpi-catalogue-specified (:114-117) cannot pass and D8 (:92-94) moves those two cases to story:kpi-ratchet-check.
- Whether Swatinem/rust-cache restores files under `target/kpi/` between CI runs (bears on the stale-measurement finding in CI; on the workstation the file persists).
- Whether the macOS package line runs doctests that nextest will not run (bears on the size of the test-set difference).
- Out of my lane, not counted in the verdict: release `kpi` job needs `image`, which is skipped on a commit without a Containerfile, so `publish` would skip on such a backfill (kpi-release-artefact-figures :28-31; design/scope). The second integration-test binary of spindle-host against the one-binary-per-crate rule (kpi-runtime-figures D1 :53-57; design). `within.sh 120` on "Check generated pages" fails the required docs job on any cold cache, e.g. a Cargo.lock change (kpi-docs-figures D3 :53; design).

```findings
- file: .engineering/planning/story/kpi-ci-job-figures.md
  line: 87
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance requires `kpi/baseline.json` to hold the three wall figures and each job to pass its comparison on the pull request, but D2 sets those values only from at least 5 `main` runs of the step this story adds, so on the pull request the baseline has no such figure and `spindle-kpi check` fails `missing` on the measured value (story:kpi-ratchet-check :26)"
- file: .engineering/planning/story/macos-lanes-within-budget.md
  line: 65
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance reports a difference between the tests the nextest run executes and the tests the four `cargo test` lines passed instead of failing on it, so the Outcome sentence \"It runs the same tests the four `cargo test` lines run today\" (:19-20) can be false on an accepted story"
- file: .engineering/planning/story/kpi-ratchet-check.md
  line: 91
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance has no case where a measurements file left in `target/kpi/measured/` by an earlier run or another commit is refused, so the `missing` rule reads the same when this run wrote a figure as when a stale file still holds it, though the measurements carry the commit (story:kpi-catalogue-specified :29)"
```
