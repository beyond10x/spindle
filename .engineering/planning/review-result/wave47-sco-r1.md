---
format: aep.planning-md/3
id: review-result:wave47-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision

story:kpi-catalogue-specified — D2 default A puts each figure (id, lane, unit, direction, how measured, tolerance) into `kpi/baseline.json` and declares none in `spindle.kpi`, although the epic promises "A types-only ESS domain `spindle.kpi` declares each key figure: its id, lane (...), unit, direction (...), how it is measured, and its tolerance" and the owner asked for "kpis on our spec", and the body does not record this as a departure (as kpi-release-artefact-figures D1 does for epic D2), so either the figures move into the specification or D2 names the departure from epic Outcome line 1 so the epic is amended with it — .engineering/planning/story/kpi-catalogue-specified.md:71 against .engineering/planning/epic/kpi-ratchet.md:14
story:kpi-build-figures — the epic promises "compile units" and `build.units` counts resolved packages (`cargo metadata` resolve nodes), a near repeat of `build.lock.packages`, and the body does not say the compile-unit figure was replaced or dropped — .engineering/planning/story/kpi-build-figures.md:23 and :53-55 against .engineering/planning/epic/kpi-ratchet.md:29
story:kpi-release-artefact-figures — the epic promises "the stripped binary per target" and the story measures `b10x-spindle` as the Package step archives it while neither `release.yml` nor `Cargo.toml` strips it, so the body neither strips before measuring nor records that the figure is the unstripped published binary — `grep -n -i strip .github/workflows/release.yml Cargo.toml` (no match) , .engineering/planning/story/kpi-release-artefact-figures.md:20 and .engineering/planning/epic/kpi-ratchet.md:33

## Known departures, judged

- Artefact sizes with a 1 % band instead of tolerance 0: recorded as a departure from epic D2 with a reason and an option B in kpi-release-artefact-figures D1 and kpi-gate-binary-figure D2. Honest, not a finding.
- Domain declares types, baseline holds each figure: finding 1. Not recorded as a departure in the body; it removes the part of the owner request the epic title leads with ("Key figures declared in the specification"). Option B (an enum of ids) still leaves lane, unit, direction, method and tolerance outside the specification.
- PostgreSQL figure checked in a non-required job: named in kpi-test-figures D5 with the reason (making the job required is the owner ruleset, which the epic forbids changing, epic :23) and option B. Honest omission, not a finding.
- Security and privacy job time not covered: named in kpi-ci-job-figures D4 with the reason (reusable workflow of beyond10x/gates) and reported. Honest omission, not a finding.
- Also named and not findings: CI wall time from the first step, not from Set up job (kpi-ci-job-figures D1); docs and CI bands from at least 5 post-change runs instead of 20 (kpi-docs-figures D1, kpi-ci-job-figures D2); notes workload has no envelope figures (kpi-runtime-figures D4); per-command figures as totals plus `commands` (kpi-runtime-figures D6).

## Coverage

Promises extracted from epic:kpi-ratchet before reading the stories: 36 (domain declaration; baseline validates; 4 check rules; runs in Gate, macOS, Build documentation, task check; no required-check change; 5 runtime figures groups + log calls; 5 test figures; 4 build figures; CI wall per required job; 4 artefact promises + before publish; 2 docs figures; D1 generated/drift-checked/ratchet names; D2 bands; D3 macOS bounds; D3 page check cached). Traced to an item: 36. Narrowed without a recorded departure: 3 (findings above). Reach beyond the parent: none (macos-lanes-within-budget and docs-page-check-cached trace to epic D3; catalogue D9 edits one line of docs/design/spindle.md stating the epic exclusion). Two items claiming one outcome: none (readers split by lane story; `--lane` only in kpi-ci-job-figures; `WITHIN_RECORD` only in kpi-test-figures).

## What I read

12 artifacts: `aep plan artifact show epic:kpi-ratchet` first, then `show` for the 11 stories; `aep plan artifact graph` (no other artifact decomposes the epic; story:test-step-within-budget, story:wasm-lanes-within-budget, story:vm-tests-under-the-runner-budget are implemented and claim none of its figures); `cat -n` of the epic file; grep of release.yml, Cargo.toml, ci.yml, pages.yml for strip and fetch-depth at fca2e6444.

## What I could not establish

- Whether the owner reads "kpis on our spec" as satisfied by a baseline file that validates against a spec schema; finding 1 asks the body to put that choice in front of him.
- Out of lane (design): kpi-ratchet-check D5 lets `kpi:take` write exact figures only, so an `improved-not-taken` sampled figure has no take path but a hand edit.
- Out of lane (design): kpi-gate-binary-figure builds with `strip=true` while the release figure is the unstripped archive binary, and both cite the same 45 853 616 / 45 919 024 byte figures.
- Out of lane (acceptance): kpi-ci-job-figures does not say which `--against` the macOS and Build documentation check steps pass.

```findings
- file: .engineering/planning/story/kpi-catalogue-specified.md
  line: 71
  category: scope
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D2 default A puts each figure (id, lane, unit, direction, how measured, tolerance) into kpi/baseline.json and declares none in spindle.kpi, although the epic promises that the domain declares each key figure and the owner asked for kpis on our spec, and the body does not record this as a departure, so either the figures move into the specification or D2 names the departure from epic Outcome line 1 so the epic is amended with it"
- file: .engineering/planning/story/kpi-build-figures.md
  line: 23
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the epic promises compile units and build.units counts resolved packages (cargo metadata resolve nodes), a near repeat of build.lock.packages, and the body does not say the compile-unit figure was replaced or dropped"
- file: .engineering/planning/story/kpi-release-artefact-figures.md
  line: 20
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the epic promises the stripped binary per target and the story measures b10x-spindle as the Package step archives it while neither release.yml nor Cargo.toml strips it, so the body neither strips before measuring nor records that the figure is the unstripped published binary"
```
