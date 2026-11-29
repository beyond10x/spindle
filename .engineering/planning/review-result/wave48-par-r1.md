---
format: aep.planning-md/3
id: review-result:wave48-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 48
relations:
- reviews: story:run-component-answers-external-causes
- reviews: story:deploy-launches-any-model
- reviews: story:kpi-ratchet-check
revision: 1
---
needs-revision (parallel-safety critic, round 1, wave 48)

1. blocker, story:kpi-ratchet-check (:206, :208-213): shares AGENTS.md with external-causes (which edits the spindle-cli row AGENTS.md:40) but names neither the collision nor where its paragraph goes; no "Shared in wave 48" block. Fix: add the block; place the paragraph as a new crates/spindle-kpi/ row after the crates/spindle-kpi-api/ row (AGENTS.md:42), not an edit to row 40; merge order external causes -> deploy -> kpi, kpi last.
2. warning, story:kpi-ratchet-check (:47, :78, :196, :202): citations read at fca2e6444. AGENTS.md:46 (website/ux row) is now :47; Taskfile.yml check ':11-41' now runs to :44 (check:the_tests_pass_within_the_budget at :44). Fix: re-read at a6657c3fa, restate the header, correct.

Verified: cli.rs hunks disjoint (external causes :326-330, :339-340, :1199-1211; deploy :824-826); cli.md generated, deploy regenerates; Cargo.lock only kpi (members = crates/*); Taskfile.yml and ci.yml only kpi; tests main.rs only external causes; deploy no AGENTS.md hunk.
Outside lane: kpi-ratchet-check depends_on kpi-catalogue-specified and macos-lanes-within-budget (active, implemented in wave 47, PR 137 pending).
