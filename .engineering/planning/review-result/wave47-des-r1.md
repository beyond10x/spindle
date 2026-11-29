---
format: aep.planning-md/3
id: review-result:wave47-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on epic kpi-ratchet
relations:
- reviews: epic:kpi-ratchet
- reviews: story:macos-lanes-within-budget
- reviews: story:docs-page-check-cached
- reviews: story:kpi-catalogue-specified
revision: 1
---
needs-revision

story:kpi-ratchet-check — its outcome reads measurements (`check`, `take`) but defines no writer of a `KpiMeasurements` file, so each lane invents one (a test binary writing JSON, `spindle-kpi measure` readers, `scripts/kpi-size.sh` in sh, a shell step writing `ci.json`) and no story turns the `WITHIN_RECORD` integer that story:kpi-docs-figures relies on into a measurement; one writer (`spindle-kpi record <id> <value>`) belongs in this story, reached through the depends_on edges every lane already has — .engineering/planning/story/kpi-ratchet-check.md:17, .engineering/planning/story/kpi-test-figures.md:28, .engineering/planning/story/kpi-release-artefact-figures.md:61, .engineering/planning/story/kpi-ci-job-figures.md:31, .engineering/planning/story/kpi-docs-figures.md:29

story:kpi-ci-job-figures — it adds the sampled figure `ci.docs.wall_ms` of job `docs`, written only in the last step, while the `spindle-kpi check --job docs` step of story:kpi-docs-figures runs earlier in the same job with no lane filter and so fails `missing` on it on CI; the body names only the `task check` call as leaving out lane `ci` and must name the docs check step too — .engineering/planning/story/kpi-ci-job-figures.md:32-33, .engineering/planning/story/kpi-docs-figures.md:20, .engineering/planning/story/kpi-ratchet-check.md:26

story:kpi-gate-binary-figure — its scope writes the size either through `crates/spindle-kpi/src/measure/`, which story:kpi-test-figures creates, or through `scripts/kpi-size.sh` of story:kpi-release-artefact-figures, chosen by which lands first, and no depends_on edge runs to either; pick one writer and record its edge — .engineering/planning/story/kpi-gate-binary-figure.md:75-76, .engineering/planning/story/kpi-test-figures.md:102, .engineering/planning/story/kpi-release-artefact-figures.md:61, aep plan artifact graph

story:kpi-gate-binary-figure — D1 rests on the Gate caching the release profile, but the pinned rust-cache caches no workspace crate (`cache-workspace-crates` default `false`), so every Gate run and every local `task check` compiles `spindle-cli` and its workspace crates at opt-level 3, and the acceptance only reports that time while story:kpi-ci-job-figures D2 sets the Gate wall band after this story lands, so the growth is taken in unheld; the acceptance needs a bound on the Gate job wall, or D1 moves to B or C — .engineering/planning/story/kpi-gate-binary-figure.md:43, .engineering/planning/story/kpi-gate-binary-figure.md:59-64, .engineering/planning/story/kpi-ci-job-figures.md:60-61, gh api repos/Swatinem/rust-cache/contents/action.yml?ref=6323deb102c322ba6fcbdcafc7e3dddab59af2b6 (action.yml:43-46)

## What I read

12 artifacts (the epic and its 11 stories), each with `aep plan artifact show`; `aep plan artifact relations`, `graph`, `validate` (valid, no line on this set) and `waves` (all 11 unassessed drafts); `Taskfile.yml:11-41,60-89,195-300`, `.github/workflows/ci.yml:19-135`, `Cargo.toml`, `.cargo/config.toml`, the rust-cache `action.yml` at its pin, and the inventory (`kpi/inventory.md` § 2.1-2.2) in the session scratch. Edges walked: 37 (14 depends_on, 11 decomposes, 12 serves), out of the set to `vision:spindle`; no cycle. Longest depends_on chain is 5 (catalogue, ratchet-check, test-figures, docs-figures, ci-job-figures); not a queue: macos-lanes-within-budget and docs-page-check-cached start beside catalogue, and runtime, test, release and gate-binary run beside each other after ratchet-check. Acceptance reads traced to a producer in the set: 18; recorded by an edge (direct, or through ratchet-check to catalogue): 17; not recorded: 1 (gate-binary to the measure surface, finding 3).

## Gate budget of kpi-gate-binary-figure

It fits the Gate timeout (30 min, `ci.yml:22`) and leaves the 120 s test step untouched: the build runs outside the test step. Estimate, not measured here: the Firecracker VM job builds the stripped musl `b10x-spindle` and its guest binaries in release with the same rust-cache in 76 s (inventory.md:220-221), so a warm Gate gains about 60 to 90 s, about 17 % of the 457 s median and most of the 20 % band ci-job-figures would set; after a `Cargo.lock` or toolchain change (cache key miss) it is near the release workflow x86_64-gnu build, 357 to 699 s, giving a Gate of about 900 to 1250 s. The rust-cache entry grows by a second profile of every dependency, and its restore is 46 s today. Each local `task check` on the shared pool gains one release build of `spindle-cli`. The defect is that none of this is bounded or held (finding 4), not that it breaks a limit.

## What I could not establish

- The real cold and warm time of that release build in the Gate and on the workstation: not run, to keep a release build off the shared pool.
- Whether the cargo shim makes that build its own pool job inside `slot task check`; the inventory says the gate commands are logged one by one (inventory.md:291-293), so likely yes, and its 10-minute bound then applies to the build alone.
- Out of lane (parallel safety), the shared `kpi/baseline.json`: 9 lane stories edit it, and runtime, test, release and gate-binary have no ordering edge among them; each body says so under "Would collide". Not a split abstraction. Trade-off for the caller: keep one file and land those four in an order, or one baseline file per lane (`kpi/baseline/<lane>.json`, a change to catalogue D2), which removes the collision. test-figures D3 A (exact test counts with `improved-not-taken`) also makes every later story that adds a test (runtime, build, ci-job) take that line again.
- Out of lane (scope): release-artefact D1 and gate-binary D2 set `percent: 1` on exact figures against epic D2 (tolerance 0); the epic is not revised to match.
- Out of lane (acceptance): docs-figures D1 and ci-job-figures D2 set values from at least 5 `main` runs after other merges, so neither closes in its own pull request.

```findings
- file: .engineering/planning/story/kpi-ratchet-check.md
  line: 17
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "its outcome reads measurements (`check`, `take`) but defines no writer of a `KpiMeasurements` file, so each lane invents one (a test binary writing JSON, `spindle-kpi measure` readers, `scripts/kpi-size.sh` in sh, a shell step writing `ci.json`) and no story turns the `WITHIN_RECORD` integer that story:kpi-docs-figures relies on into a measurement; one writer (`spindle-kpi record <id> <value>`) belongs in this story, reached through the depends_on edges every lane already has"
- file: .engineering/planning/story/kpi-ci-job-figures.md
  line: 32
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "it adds the sampled figure `ci.docs.wall_ms` of job `docs`, written only in the last step, while the `spindle-kpi check --job docs` step of story:kpi-docs-figures runs earlier in the same job with no lane filter and so fails `missing` on it on CI; the body names only the `task check` call as leaving out lane `ci` and must name the docs check step too"
- file: .engineering/planning/story/kpi-gate-binary-figure.md
  line: 75
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "its scope writes the size either through `crates/spindle-kpi/src/measure/`, which story:kpi-test-figures creates, or through `scripts/kpi-size.sh` of story:kpi-release-artefact-figures, chosen by which lands first, and no depends_on edge runs to either; pick one writer and record its edge"
- file: .engineering/planning/story/kpi-gate-binary-figure.md
  line: 43
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D1 rests on the Gate caching the release profile, but the pinned rust-cache caches no workspace crate (`cache-workspace-crates` default `false`), so every Gate run and every local `task check` compiles `spindle-cli` and its workspace crates at opt-level 3, and the acceptance only reports that time while story:kpi-ci-job-figures D2 sets the Gate wall band after this story lands, so the growth is taken in unheld; the acceptance needs a bound on the Gate job wall, or D1 moves to B or C"
```
