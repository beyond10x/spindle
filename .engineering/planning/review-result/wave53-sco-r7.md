---
format: aep.planning-md/3
id: review-result:wave53-sco-r7
kind: review-result
status: active
title: Plan critic (scope), round 7, on wave 53
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
approve

None of the revision 6 changes (D10-D14) opens a gap or adds work the epic did not ask for. Each place where the story departs from the epic's wording is written down as a decision.

- **D10:** the docs wall step goes before "Upload the exact built site" (`pages.yml:74-82`), which runs only on a push to `main`. So the epic's phrase "measured by a last step of the job from the job's start" (`.engineering/planning/epic/kpi-ratchet.md:46`) still holds on pull requests, and the story states the change.
- **D11:** a run without its Rust cache is reported as not held. This cuts back the epic's "a figure missing" rule for those runs. The story says so in its acceptance headline (`plan/kpi-ci-job-figures.md:150-152`) and in D11 (`:113-122`), so it is a stated narrowing, not a silent one.
- **D12:** Gate and macOS are seeded from the 20 most recent `main` runs that restored the cache, which keeps them close to the epic's D2. Docs is seeded from at least 5 re-runs of the pull request's job. That departure was already in revision 5 as a fallback, and D12 now gives the reason: the docs job's steps changed in wave 52.
- **D10 also rewrites the `measured_by` text** in `ess/kpi/ci.json`. That file is the story's own hand-written catalogue. Nothing is generated from it, and only `ess/kpi/docs.json` is parsed for `measured_by` (`scripts/gate-scripts.adversary-test.sh:941`). So the epic's D4 rule that "the lane stories touch no ESS source" still holds.
- **D13 and D14** narrow nothing. A faster run still fails as an improvement not taken (`crates/spindle-kpi/src/rules.rs:291-303`), and the macOS end time is still measured from the job's start, before `spindle-kpi` compiles.
- **Required checks:** the four are `common / Security and privacy`, Gate, macOS and Build documentation (`.engineering/planning/story/firecracker-vm-cases-measured.md:86`). Neither PostgreSQL nor Firecracker VM is one. The story covers three and says it does not cover the fourth (D4). That is a stated omission, not a gap.

**Coverage count:** I took 14 promises from the epic. 5 belong to lane `ci`, and all 5 trace to `story:kpi-ci-job-figures`:
- the CI wall figures for the required jobs;
- seeding in the story's own change, so its pull request holds a baseline;
- the band set from the spread and recorded beside the figure;
- each check step holds its own job and lanes, inside the required jobs, with no ruleset change;
- each lane's change records its figures and adds their baseline values.

The other 9 trace through the graph to the other stories: catalogue-specified, ratchet-check, runtime, test, build, docs, release-artefact, macos-lanes and docs-page-check-cached.

**What I read:** 1 epic, 1 story (revisions 5 and 6 in scratch, plus the store copy), the scoper's report and the graph. Commands: `aep plan artifact show epic:kpi-ratchet`, `aep plan artifact show story:kpi-ci-job-figures` and `aep plan artifact graph`. I also checked the cited lines at a981cd904 in `ci.yml`, `pages.yml`, `Taskfile.yml`, `scripts/kpi-catalogue.adversary-test.sh`, `scripts/gate-scripts.adversary-test.sh`, `rules.rs` and `baseline.rs`, and every one matched.

**What I could not establish:**
- **What rust-cache's `cache-hit` reports.** There is no local copy of its source, and the story leaves this unverified too (D11). If a pull request that changes `Cargo.lock` or the toolchain gets `false`, those changes are never held for lane `ci`. That is the design and acceptance critics' question.
- **The Gate seed may fail the story's own pull request.** D12 takes the Gate seed from runs before wave 52, but this pull request's Gate includes wave 52's extra work. Its Gate value may land outside the band. That is in the acceptance lane.
- **A missing dependency edge.** In the store, the story has no `depends_on story:kpi-test-figures` edge, although D9 says it lands after the test lane. It does not matter now because that story shipped in wave 51; it belongs to the parallel-safety lane.
- **The store copy is old.** It still holds revision 5 (title "…in its last step"). Writing revision 6 is the caller's step.

```findings
[]
```
