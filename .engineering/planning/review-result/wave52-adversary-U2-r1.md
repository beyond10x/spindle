---
format: aep.planning-md/3
id: review-result:wave52-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 52 U2
relations:
- reviews: story:kpi-docs-figures
revision: 1
---
unit: story:kpi-docs-figures (wave 52 U2), commit 6e895b7fb; my cases are in 5d5863669
verdict: NEEDS-CHANGE
cases: executed 133→135, red 2
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory (part 6)
needs-coordinator: which fix to take for finding 1. The `cache-on-failure` fix also needs a change to the existing `with:` case at `scripts/gate-scripts.adversary-test.sh:718`. The untimed-build fix changes what `docs.page_check_ms` measures, so it needs a new seed.

`133` is 135 minus my 2 cases. I did not run the suite before writing them.

**1. Diff stat (`git diff --stat 6e895b7fb HEAD`)**
```
 scripts/gate-scripts.adversary-test.sh | 41 ++++++++++++++++++++++++++++++++++
 1 file changed, 41 insertions(+)
```
Commit: `5d5863669ee58f6a51662ed5251665b45a26f20a`. Only the test file changed. Not pushed. The leak grep of the diff and the commit message found nothing.

**2. Cases added (`scripts/gate-scripts.adversary-test.sh`), run alone before the suite, both red**
- **:1088-1106, cold cache:** asserts the Build documentation job either sets `cache-on-failure` on its rust-cache step, or compiles spindle-docs in an untimed `cargo build` step before "Check generated pages".
- **:1108-1123, band against seed resolution:** asserts each sampled docs band covers the seed's spread plus one second on each side.

Output of the run alone (exit 1, 0.02 s):
```
gate-scripts-adversary: FAIL: pages.yml: a cold cache fails docs.page_check_ms, and the rust-cache step saves only on success, so no later run restores a cache: no cache-on-failure on the rust-cache step and no untimed cargo build of spindle-docs before Check generated pages
gate-scripts-adversary: FAIL: a docs band excludes values its seed holds at one second of resolution: docs.page_check_ms: band 11935..19065 ms, its seed 12000..17000 ms in whole seconds;docs.build_ms: band 13865..45135 ms, its seed 21000..45000 ms in whole seconds;
gate-scripts-adversary: 2 of 2 case(s) failed
```
Both cases go green on fixed stubs: a pages.yml with `cache-on-failure: true` (or with an untimed build step), and a catalogue with percent 30 and 56.

**3. Suite run, after the cases**
`slot sh scripts/gate-scripts.adversary-test.sh` took 11.2 s and exited 1:
```
gate-scripts-adversary: FAIL: pages.yml: a cold cache fails docs.page_check_ms, ... (as above)
gate-scripts-adversary: FAIL: a docs band excludes values its seed holds ... (as above)
gate-scripts-adversary: 2 of 135 case(s) failed
```

**4. Findings, covering 6e895b7fb**

**F1: a cold cache locks the job red with no way back** (`.github/workflows/pages.yml:39`, `:67`). Origin: introduced. NEEDS-CHANGE, blocker.
- **What was measured:**
  - The pinned rust-cache (`action.yml:74`) saves only when the job succeeded: `post-if: success() || env.CACHE_ON_FAILURE == 'true'`.
  - A cold "Check generated pages" took 286-499 s in 83 runs (2026-11-28/29). That is far above the 19065 ms upper edge, so the check fails it as worse, the job fails, and no cache is saved.
  - The next run is cold again, on main and on every PR. A re-run does not help.
  - Before this unit, cold runs passed under the 660 s bound and saved the cache, so the cache recovered on its own.
- **What reaches it:** a run that restores no cache at all. That happens when:
  - the toolchain or an environment variable starting with `CARGO`/`RUST` changes;
  - the cache expires after 7 days without a run;
  - the cache is evicted. Eviction is happening now: the repository's cache use is 11.8 GB in 11 entries, and the older docs key `v0-rust-build-…-8c7750bb` is already gone while caches accessed later survive.
- **Your point (a):**
  - A `Cargo.lock` change does **not** cost about 350 s. The restore key falls back to the older cache: runs 46333058243 and 46380809669 each saved a new key and measured 17.819 s and 16.155 s.
  - 0 of the 15 runs since the cache landed were cold.
  - The real risk is the lock-in above, not how often a run is cold.
- **Fix, without loosening the ratchet:** either
  - set `cache-on-failure: true` on the rust-cache step: one red run, then it recovers. This conflicts with the existing case at `:718`.
  - or add an untimed `cargo build --locked -p spindle-docs` before the timed step: the whole suite passes, but the figure becomes generation time only and needs a new seed.

**F2: the bands sit exactly on the seed's extremes, and the seed was read in whole seconds** (`ess/kpi/docs.json:12`, `:22`; `kpi/baseline/docs.json:10`, `:20`). Origin: introduced. NEEDS-CHANGE, warning.
- **What was measured:** I read the exact `within:` times from the job logs of the 15 warm runs:
  - Values: 11.945, 12.069, 12.132, 12.260, 12.420, 12.537, 14.485, 15.556, 15.569, 16.087, 16.155, 16.414, 16.777, 17.090, 17.819 s.
  - Main run 46338052850 measured **11945 ms, 10 ms above the 11935 lower edge**. Four of the 15 runs are within 0.33 s of that edge.
  - Step times run on average 0.312 s above the `within.sh` times, so the seed median (15500) is biased high. The `within.sh` median of the same 6 main runs is 15027.
  - Build: since the seed window, 1 of 44 runs was over the 45135 ms edge (76 s, run 46278259786), and one run (45 s step, 46277999807) sat on it.
- **Your point (b):**
  - Page check: about 4-6 % of runs red as improved-not-taken (fast runs cluster at mean 12.23 s, sd 0.22 s; a distribution-free estimate gives 1/16).
  - Build: about 2-5 % red as worse.
  - Together, about **6-10 % of jobs red from noise alone**.
- **What reaches it:** every run of the job on a PR or on main.
- **Fix:** seed from the logged `within:` times rather than step seconds, or widen each band by the one-second resolution of its source.

**5. Attacked, could not break**
- **Missing record file:** `within.sh` writes the file before it exits (`within.sh:40-43`). A step that fails or times out ends the job, and the record steps are then skipped by the implicit `success()`.
- **Step failing before `within.sh` writes:** not reachable. Only a kill by `timeout-minutes` does it, and that skips the steps after it.
- **First PR, where HEAD^1 has no `docs.json`:** the check prints a note and still compares (`rules.rs:185-232`). I checked this by reading, not by running.
- **Fork or planning-only PR:**
  - Nothing in the job needs a secret, so a fork PR is unaffected.
  - On a planning-only PR every step is skipped.
  - JSON files count as code (`changed-paths.sh:31-34`), so a PR that loosens a baseline still gets checked.
- **Exact `if:`:** enforced by `pages_kpi_departures` and by `pages_departures`.
- **Mutants of pages.yml:** each of these turned the existing suite red:
  - no `timeout-minutes` on the page check;
  - no `timeout-minutes` on the build;
  - the check moved before the record steps;
  - no `WITHIN_RECORD` on the page check;
  - no `WITHIN_RECORD` on the build;
  - `continue-on-error` on the check step.

**6. Written outside the worktree**
`<local path>`, the assigned scratch directory. It holds the run and step dumps (`runs.json`, `run-*.json`, `steps.txt`, `within.txt`, `log-46380809669.txt`), the scripts `steps.sh`, `within.sh`, `alone.sh`, `alone.run.sh` and `mutants.sh`, the stubs `pages.fixed.yml`, `pages.fixed2.yml` and `docs.fixed.json`, the `mutants/` directory, `work/` and `commit-msg.txt`.

```findings
- file: .github/workflows/pages.yml
  line: 39
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: rust-cache saves only on job success, so a cold run fails docs.page_check_ms as worse, saves no cache, and every later run on main and PRs stays cold and red; case at scripts/gate-scripts.adversary-test.sh:1088 is red
- file: ess/kpi/docs.json
  line: 12
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: bands sit exactly on the extremes of a seed read in whole-second step times while within.sh records ms; a main run measured 11945 ms against the 11935 edge, about 6-10 % of jobs red from noise; case at scripts/gate-scripts.adversary-test.sh:1108 is red
```
