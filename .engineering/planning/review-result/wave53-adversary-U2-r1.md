---
format: aep.planning-md/3
id: review-result:wave53-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
revision: 1
---
unit: wave 53 U2, story:kpi-sampled-band-holds-runner-spread, at 4b40a81b9; my cases are commit 81eadd493 on adv/w53-band
verdict: NEEDS-CHANGE
cases: executed 2760→2763, red 2
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 path (the scratch directory)
needs-coordinator: the two docs figures still need their 20-run seeds. Until then case 2 stays red by design.

**1. Diff stat** (`git show --stat 81eadd493`)
```
 .../tests/spindle-kpi/adversary_w53_u2.rs          | 180 +++++++++++++++++++++
 crates/spindle-kpi/tests/spindle-kpi/main.rs       |   1 +
 2 files changed, 181 insertions(+)
```
Both are test files. I changed no implementation file.

**2. Cases** in `crates/spindle-kpi/tests/spindle-kpi/adversary_w53_u2.rs`. I ran them alone first, with `cargo nextest run -p spindle-kpi -E 'test(~adv_w53_u2)'`.

- **Case 1: `adv_w53_u2_reband_under_the_decision_the_entry_already_carries_passes_check_against_its_start` — red.** It asserts that whatever `reband` does, refuse or write, the result passes `check --against` the revision it started from. Output:
  ```
  reband answered:
  kpi: reband: s.m band 40 % to 59 % from its spread of 31 runs (median 266000, min 169000, max 370000), authorized by approval-record:wave53-approval; wrote kpi/baseline/test.json and ess/kpi/test.json
  and check --against its start answered:
  kpi: baseline-worse-without-decision s.m: tolerance percent 59, absolute 0 is wider than percent 40, absolute 0 on the compared revision, and its authorized_by approval-record:wave53-approval is the compared entry's, no decision of this change
  ```
- **Case 2: `adv_w53_u2_every_committed_sampled_band_is_the_rule_of_its_spread_of_twenty_runs` — red.** It reads the workspace's `ess/kpi/*.json` and `kpi/baseline/*.json` and asserts the acceptance line: 9 sampled figures, each percent equal to the rule applied to its spread, and each spread with at least 20 runs. Output:
  ```
  committed sampled bands off the rule:
  ci.docs.wall_ms: a spread of 7 runs
  ci.docs.wall_ms: percent Some(18), the rule gives 24
  docs.page_check_ms: a spread of 15 runs
  docs.page_check_ms: percent Some(1669), the rule gives 265
  ```
- **Case 3: `adv_w53_u2_the_rule_at_its_integer_edges` — green.** It covers:
  - max == min gives 0 %;
  - a median of 0 or below is an error;
  - ceil rounding (50 % and 22 %);
  - even-count medians, including negative values and i64::MAX;
  - i64 extremes, which give no panic;
  - a fixed-seed walk of 20,000 valid spreads, where the new band is never below the old rule's and every run of a seed lies inside its own band.

**3. Suite**, run after the cases existed.
- `slot task check` (my one run) exited 201. It stopped at `cargo fmt -- --check` on my own new file, before the test step. Steps that ran before it passed, including `check:the_generated_types_have_no_drift` and `kpi-catalogue-adversary`. I formatted the file and re-checked with `cargo fmt -- --check`, which passed.
- `slot task check:the_tests_pass_within_the_budget`:
  ```
  Starting 2763 tests across 47 binaries (260 tests skipped)
  Summary [  61.454s] 2763 tests run: 2761 passed, 2 failed, 260 skipped
  FAIL spindle-kpi adversary_w53_u2::adv_w53_u2_every_committed_sampled_band_is_the_rule_of_its_spread_of_twenty_runs
  FAIL spindle-kpi adversary_w53_u2::adv_w53_u2_reband_under_the_decision_the_entry_already_carries_passes_check_against_its_start
  within: 61.983 s of 120 s, the command failed with status 100
  ```
  - The step's exit is 201. Each new case takes under 0.05 s.
  - `cargo nextest run --workspace --locked --no-run` took 137.5 s. That build step has no bound by design.
  - The before count, 2760, is the implementor's reported number.

**4. Findings**

- **F1: `reband` accepts a decision the entry already carries.** Measured at `crates/spindle-kpi/src/baseline.rs:408-415`; CONFIRMED, introduced.
  - `reband` widens the band under `--authorized-by D` even when the entry already carries D on the compared revision, and reports "authorized by D".
  - `widened` (`rules.rs:433-437`) treats a carried decision as no decision, so the tree `reband` leaves is refused.
  - What reaches it: this unit's own `ci.macos.wall_ms`. At the base eef354d72 that entry already carries `approval-record:wave53-approval` at 40 %. On this tree, `spindle-kpi check --job macos --lane ci --against eef354d72` prints `baseline-worse-without-decision ci.macos.wall_ms ... is the compared entry's`.
  - Why CI passes anyway: the pull request into main compares against HEAD^1 = main, which has no `kpi/baseline/ci.json`. D5 counts on that.
  - Suggested fix: `reband` refuses a decision equal to the entry's current `authorized_by`, as `seed` should, and `ci.macos.wall_ms` gets a decision of its own.
- **F2: two committed bands do not follow the rule.** At `ess/kpi/ci.json:32` (18 %, 7 runs, the rule gives 24 %) and `ess/kpi/docs.json:12` (1669 %, 15 runs, the rule gives 265 %); NEEDS-CHANGE, introduced (an acceptance gap).
  - These are the two pending docs figures. Case 2 is the program that holds the acceptance line, so it stays red until the coordinator's seeds land.
  - `ci.docs.wall_ms` at 18 % is narrower than its own rule.
- **F3: CHANGELOG states the docs seed as done.** `CHANGELOG.md:36` says "Build documentation's is seeded from 20 attempts … run 46411284374", but `kpi/baseline/ci.json` still holds the 7-run seed. The same applies to the `ess/domains/kpi.yaml:99` "at least 20" text against the 15- and 7-run spreads. CONFIRMED, introduced, note.
- **F4: the history case cannot fail for any factor of 125 or more.** At `crates/spindle-kpi/tests/spindle-kpi/take.rs:240`; CONFIRMED, introduced, note.
  - A scratch backtest of the committed history gives the outside count per factor: 100 → 4, 110 → 3, 113 → 1, 125 to 160 → 0.
  - So a BAND_FACTOR of 125 or 1000 passes it; only the seed and reband cases catch 125.
  - The case checks the code against its own calibration data and does not test the 0.5 % bound. The story says this itself.

**5. Attacked without breaking it**
- **i128 arithmetic:** no overflow. A band over i64 is an error, not a panic.
- **Ceil, median 0, even count, max == min:** all correct.
- **Narrower than the old rule:** never, because ceil(1.5x) ≥ ceil(x).
- **Negative lower edge at 111 % and 258 %:** `band` and the check compare in i128 with no saturation. Below-zero values simply never fire `improved-not-taken`, which is the cost the story accepts in D3.
- **reband behaviour:** a second run writes nothing. A hand-widened catalogue narrows without a decision and keeps `absolute`. A narrowing never touches the baseline.
- **Inconsistent spreads:** `parse_baseline` refuses min > median.
- **The 20-run refusal:** only `seed` and `reband` apply it; `check` does not lock out the existing 15- and 7-run figures.
- **The seven rebanded percents:** each matches the rule.
- **Fixtures of 18336e24e:** both are byte copies (`cmp` against `git show`). The check case reads them through `include_str!` and the workspace files from disk; it uses no git history at run time.
- **Generated files:** the 12 extra files changed only in digest headers and the Spread description. The drift check passed.
- **Leak grep** of the diff and the commit message: clean.

**6. Paths outside the worktree**
- `<local path>`, holding `cases.log`, `check.log`, `suite.log`, `backtest.awk` and `commit-msg.txt`.
- I wrote no mutant copy and no private target directory.

```findings
- file: crates/spindle-kpi/src/baseline.rs
  line: 415
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: reband widens under an authorized_by the entry already carries, which widened() rejects, so check --against the start (eef354d72 for ci.macos.wall_ms) reports baseline-worse-without-decision
- file: ess/kpi/docs.json
  line: 12
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: docs.page_check_ms (1669 %, 15 runs) and ci.docs.wall_ms (ess/kpi/ci.json:32, 18 %, 7 runs) break the acceptance that every committed sampled band equals the rule of a spread of at least 20 runs
- file: CHANGELOG.md
  line: 36
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the changelog says Build documentation's band is seeded from 20 attempts of run 46411284374 while the committed seed is still 7 runs at 18 %
- file: crates/spindle-kpi/tests/spindle-kpi/take.rs
  line: 240
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the history case gives 0 of 79 for every factor of 125 or more, so it cannot catch a factor mutant from 125 upward and shows no bound
```
