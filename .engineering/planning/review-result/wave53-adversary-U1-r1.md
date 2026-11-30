---
format: aep.planning-md/3
id: review-result:wave53-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 53 U1
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
unit: wave 53 U1 of spindle, story:kpi-ci-job-figures; findings cover 34915bdee, and my cases are commit d514ab7dba151f623e155b2a42c72ba116b0c898 on adv/w53-kpici
verdict: NEEDS-CHANGE
cases: executed 179→184, red 5
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 7 paths, listed in part 6
needs-coordinator: the Gate and docs seed (finding 1) is already yours to do. All three figures must land in the same change, because one missing entry fails all three jobs.

**1. Diff stat** (one test file, no implementation file)
```
 scripts/gate-scripts.adversary-test.sh | 51 ++++++++++++++++++++++++++++++++++
 1 file changed, 51 insertions(+)
```
Commit: `d514ab7db test: adversary cases for the CI wall figures, five red`. The leak grep of the diff and the commit message found nothing. Not pushed.

**2. Cases added** to `<local path>`, at lines 1526-1575. All 5 are red now.

- **adv-baseline** (:1528): `kpi/baseline/ci.json` must have one entry per value of the `spindle.kpi_ci.Figure` enum.
- **adv-end-first** ×3, one each for Gate, macOS and docs (:1542): a wall step with `cargo build -q --locked -p spindle-kpi` placed before `ended=$(date +%s)` must be refused by `wall_departures`.
- **adv-docs-upload** (:1566): `kpi-ci-span.sh` run on a Build documentation run that has no wall step, where Upload ran, must stop the span before Upload. Expected `601 88000`.

Red output from the first run, which executed only these cases (a driver in scratch, 0.2 s):
```
gate-scripts-adversary: FAIL: adv-baseline: kpi/baseline/ci.json has no entry for [ ci.gate.wall_ms ci.docs.wall_ms ] of spindle.kpi_ci.Figure: unmatched fails every wall step of lane ci
gate-scripts-adversary: FAIL: adv-end-first: Gate's wall step that builds spindle-kpi before it takes the end time is not refused
gate-scripts-adversary: FAIL: adv-end-first: macOS's wall step that builds spindle-kpi before it takes the end time is not refused
gate-scripts-adversary: FAIL: adv-end-first: Build documentation's wall step that builds spindle-kpi before it takes the end time is not refused
gate-scripts-adversary: FAIL: adv-docs-upload: kpi-ci-span.sh 'Build documentation' 601 does not print '601 88000' (the span before Upload): exit 0 [601 108000;] []
gate-scripts-adversary: 5 of 5 case(s) failed
exit=1
```

**3. Suite run** (after the cases existed; about 18 s)
`slot sh scripts/gate-scripts.adversary-test.sh` → exit 1, `5 of 184 case(s) failed`, and the same 5 FAIL lines as above. The before count of 179 is 184 minus my 5 cases, which always run; I did not make a separate run with them left out. I did not run `task check`.

**4. Findings**

1. `kpi/baseline/ci.json:3`, acceptance, blocker, NEEDS-CHANGE, introduced.
   - **Measured:** the baseline has only `ci.macos.wall_ms`. I ran the real check: `GITHUB_ACTIONS=true cargo run -q --locked -p spindle-kpi -- check --job macos --lane ci --against HEAD^1` with a macOS measurement of 268000 exits 1 and prints:
     ```
     kpi: unmatched ci.gate.wall_ms: variant of spindle.kpi_ci.Figure without an entry in kpi/baseline/ci.json
     kpi: unmatched ci.docs.wall_ms: ...
     ```
     There was also a `stale` line, but I caused it: I committed while the probe waited in the queue.
   - **What reaches it:** every run of the three jobs with the cache restored. `unmatched` covers the whole lane (`crates/spindle-kpi/src/rules.rs:226`, `:308-340`), so the macOS job fails too, even though its own figure is seeded.
   - **Is that what we want:** it is the existing rule. It forces all three figures to be seeded in one change. The span helper still accepts PR re-runs whose wall step failed (the span stops at the wall step), so seeding from re-runs is not blocked.
2. `scripts/gate-scripts.adversary-test.sh:1227` (`wall_departures`), mutant, warning, NEEDS-CHANGE, introduced.
   - **Measured:** the structure check matches the record line by its prefix and never checks that `ended=$(date +%s)` comes first. A wall step that compiles before reading the clock passes. The cold-run case cannot catch it either, because its stub `cargo` returns at once.
   - **What reaches it:** nothing today. `ci.yml:147`, `:326` and `pages.yml:82` all take the end time first.
   - **Fix:** require the first line of the wall step's `run:` to be `ended=$(date +%s)`.
3. `scripts/kpi-ci-span.sh:57`, boundary, note, INFEASIBLE, introduced.
   - **Measured:** on a docs run with no wall step, `$stop` is the first post step, so a successful Upload is counted: 108000 instead of 88000. D2 says the docs span ends before Upload.
   - **What reaches it:** only pages.yml `main` runs from before this story. D12 seeds docs from PR re-runs, which have the wall step.
   - **Fix:** also stop at "Upload the exact built site".
4. `kpi/baseline/ci.json:9` (macOS seed), judgement, warning, CONFIRMED, introduced.
   - **Measured:** 268000 ± 37 % (the band rounds up to 99160 ms) gives a window of 168840 to 367160. The seed's minimum, 169000, is 160 ms inside the lower edge.
   - I ran `kpi-ci-span.sh macOS` over the last 40 `main` runs: 31 counted, 30 in the band. Run 46204342018 (370000) would fail as worse.
   - The 6 most recent runs are all inside: 322000, 341000, 169000, 311000, 298000, 270000. Run 46351738469 sits at 169000.
   - A run of 168 s or less fails as improved-not-taken. The spread has two clusters, about 170-190 s and 290-340 s.

**5. Attacked, could not break**
- **Offset between the wall step and the span helper:** both start when the start step starts and end when the step before the wall step ends; the API's step times are whole seconds. The difference is 2 s at most, with no bias in one direction.
- **Seconds against milliseconds:** both use `date +%s`, which works the same with BSD and GNU `date`. The value is always a multiple of 1000.
- **Empty `KPI_CACHE_HIT`:** it gives "not held" and exit 0. The rust-cache step and the wall step have the same `if:`, so the wall step never runs when the cache step was skipped.
- **Wall step after a failed step:** it is skipped, because GitHub applies `success()` by default. `always()` is refused by the wall-if check.
- **Planning-only change:** the wall step's `if:` matches the job's own work condition in all three jobs.
- **`kpi-ci-span.sh` edge cases:**
  - A re-run attempt uses the `/attempts/<n>/jobs` path.
  - Skipped steps are filtered out.
  - A cancelled or still-running step does not have conclusion `success`, so the run is left out.
  - `per_page=100` is enough for the 4 jobs in ci.yml.
- **`--against HEAD^1` on the PR that adds `kpi/baseline/ci.json`:** the check notes that the file is not on that revision and still compares the figure (`rules.rs:227-232`).
- **`cache-hit` on a PR that restores `main`'s cache:** in rust-cache's `src/restore.ts:45-62` at 6323deb1, `cache-hit` is true only on an exact key match. The span helper filters on the same "full match: true" log line (`:49`).

**6. Paths written outside the worktree**
- `<local path>`
- `<local path>`
- `<local path>`
- `<local path>`
- `<local path>`
- `<local path>`
- `<local path>` (made by the driver, which deletes it at the end)

I took no worktree lease: the `worktree` CLI here has no lease command.

**7. Findings block**
```findings
- file: kpi/baseline/ci.json
  line: 3
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: ci.gate.wall_ms and ci.docs.wall_ms have no baseline entry, so the lane-wide unmatched rule makes every wall step of lane ci exit 1 on a cache hit, the macOS job's included.
- file: scripts/gate-scripts.adversary-test.sh
  line: 1227
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: wall_departures does not require ended=$(date +%s) as the wall step's first line, so a wall step that compiles spindle-kpi before reading the clock passes the structure check.
- file: scripts/kpi-ci-span.sh
  line: 57
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: on a Build documentation run without the wall step the span runs to the post steps and counts the upload step, where D2 ends it before the upload; only pre-story main runs reach it.
- file: kpi/baseline/ci.json
  line: 9
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the macOS band's lower edge (168840) is 160 ms under the seed minimum and a recent run sits at 169000, so a slightly faster cached run fails as improved-not-taken; 1 of 31 recent cached main runs (370000) falls outside on the worse side.
```
