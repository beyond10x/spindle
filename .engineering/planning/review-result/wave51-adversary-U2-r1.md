---
format: aep.planning-md/3
id: review-result:wave51-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 51 U2
relations:
- reviews: story:kpi-test-figures
revision: 1
---
unit: story:kpi-test-figures (wave 51 U2), cases committed as 225093f0f on adv/w51-kpitest; findings cover 3ad80105c
verdict: NEEDS-CHANGE
cases: executed 27→31, red 4
origin: introduced 5 / pre-existing 1 / undecided 0
wrote-outside-worktree: 4 paths
needs-coordinator: a decision on the step band (27 % committed, the catalogue had 25 %); and the test count has to be taken for my 4 new tests (2725→2729, `task kpi:take`, story D3), or `task check:kpi` fails with improved-not-taken

**1. Diff** (`git --no-pager diff --stat 3ad80105c HEAD`)
```
 .../tests/spindle-kpi/adversary_w51_u2.rs          | 136 +++++++++++++++++++++
 crates/spindle-kpi/tests/spindle-kpi/main.rs       |   1 +
 2 files changed, 137 insertions(+)
```
Both are test files. No implementation file changed. No base or mutant copy made.

**2. Cases** (`crates/spindle-kpi/tests/spindle-kpi/adversary_w51_u2.rs`). I ran each one alone first with `cargo nextest run -p spindle-kpi -E 'test(~adversary_w51_u2::)'`, exit 100. All four are red now.

- `adv_w51_u2_a_test_filtered_out_for_another_reason_than_ignored_is_not_dropped_silently`: a list with 3 tests (one runs, one is ignored, one is left out by the default-filter). The case expects run + skipped = 3, or a refusal.
  ```
  assertion `left == right` failed: the list names 3 tests; measured Some(1) run and Some(1) skipped, one test counted nowhere:
  kpi: nextest list list.json: 1 tests run, 1 skipped
    left: 2
   right: 3
  ```
- `adv_w51_u2_a_binary_the_list_did_not_list_is_refused`: a suite with `"status": "skipped"` must be refused.
  ```
  assertion `left == right` failed: kpi: nextest list list.json: 1 tests run, 0 skipped
  kpi: recorded t.tests 1 ...
    left: 0
   right: 2
  ```
- `adv_w51_u2_a_junit_report_cut_after_a_whole_case_is_refused`: the header says 3 tests, the file has 1 case and no closing tag. It must be refused.
  ```
  assertion `left == right` failed: kpi: junit cut.xml: test cases 1, the slowest 0.100 s: s::s fast
  kpi: recorded t.slowest 100 in ./target/kpi/measured/t.slowest.json
    left: 0
   right: 2
  ```
- `adv_w51_u2_a_first_seed_wider_than_the_catalogue_band_needs_a_decision`: the catalogue band is 25 %, the lane has no baseline entry yet, and the runs give 27 %. The case expects a refusal that names AUTHORIZED_BY, with nothing written.
  ```
  assertion `left == right` failed: kpi: seed: s.a 100 from 3 runs (r1 to r3), min 73, max 127, band 27 %; wrote kpi/baseline/test.json and ess/kpi/test.json
    left: 0
   right: 2
  ```

**3. Suite run** (after the cases existed): `cargo nextest run --locked -p spindle-kpi --no-fail-fast`, exit 100.
```
    Starting 31 tests across 3 binaries
        FAIL ( 1/31) adversary_w51_u2::adv_w51_u2_a_first_seed_wider_than_the_catalogue_band_needs_a_decision
        FAIL ( 3/31) adversary_w51_u2::adv_w51_u2_a_binary_the_list_did_not_list_is_refused
        FAIL ( 4/31) adversary_w51_u2::adv_w51_u2_a_junit_report_cut_after_a_whole_case_is_refused
        FAIL ( 5/31) adversary_w51_u2::adv_w51_u2_a_test_filtered_out_for_another_reason_than_ignored_is_not_dropped_silently
     Summary [   0.392s] 31 tests run: 27 passed, 4 failed, 0 skipped
```
The "before" count of 27 is the number of spindle-kpi PASS lines in the implementor's `task check` log. Clippy on spindle-kpi with `-D warnings` and `cargo fmt --check` are clean. I did not run `task check`.

**4. Findings** (they cover 3ad80105c)

| file:line | measured | what reaches it | verdict | origin |
|---|---|---|---|---|
| `ess/kpi/test.json:32` | step band 27 % against the catalogue's 25 % on base, with no decision. `check:kpi` does not stop it: HEAD^1 has no `kpi/baseline/test.json`, so the widening check never runs. | This PR | NEEDS-CHANGE | introduced |
| `crates/spindle-kpi/src/baseline.rs:251` (doc at :205-207) | `seed` asks for authorized_by only when the figure already has a baseline entry. The doc says any band wider than the catalogue's needs it. Case 4 is red. | The unit's own seed run. baseline.rs did not change since 32fd8fed1, so the gap reproduces on base. | CONFIRMED | pre-existing |
| `crates/spindle-kpi/src/measure/nextest.rs:40` | A mismatch whose reason is not `ignored` counts as neither run nor skipped. Case 1 is red. | Nothing today: profile.default has no default-filter. With one, adding a test and filtering out another keeps both counts. | INFEASIBLE | introduced |
| `crates/spindle-kpi/src/measure/nextest.rs:24` | A suite's `status` is never read, so a binary that was not listed counts 0 tests. Case 2 is red. | Nothing: `--workspace` with no filter lists every binary. A net loss of tests still fails the exact count. | INFEASIBLE | introduced |
| `crates/spindle-kpi/src/measure/junit.rs:87` | A report cut after a whole `</testcase>` is read as complete. The `tests=` header and the closing tag are not checked. Case 3 is red. | Nothing found: nextest writes the report once at the end, and a failed run stops the task first. | INFEASIBLE | introduced |
| `Taskfile.yml:96`, `:228` | A WITHIN_RECORD set in the shell overrides the task's own `env:` (probe on task 3.54.0: `WITHIN_RECORD=from-os task x` printed `from-os`). Nothing deletes `target/kpi/within/` before the step. A leftover file from an earlier run would then be recorded under the new HEAD. | Nothing sets it in the shell today. kpi-build-figures and kpi-docs-figures plan to use WITHIN_RECORD. Locally sampled figures are not compared; on CI the checkout is fresh, so the file is missing and the record is refused. | INFEASIBLE | introduced |

Fixes, not applied:
- The step band: keep 25 %, or seed again with `AUTHORIZED_BY` (D6).
- `seed`: also compare against the catalogue's own percent when the figure has no baseline entry.
- The nextest reader: refuse any mismatch reason other than `ignored`, and any suite whose status is not `listed`.
- The JUnit reader: require `</testsuites>`, and require the number of cases read to equal its `tests=` value.
- The step: `rm -f` the WITHIN_RECORD file before `within.sh` runs.

**5. Attacked, could not break**
- Seeded bands follow D4 exactly. I recomputed median and ceil(max reach / median) from the implementor's 20-run files: step 76299 / 27 %, slowest 13094 / 74 %, postgres 69853 / 23 %. I checked 3 runs against the raw Gate logs and they match. The 74 % slowest band comes from older runs (about 22.7 s, conformance explore tests), so the slowest test can reach about 22.8 s before the check fails. That is how D4 is written.
- Catalogue and enum: the table section of `scripts/kpi-catalogue.adversary-test.sh` passes on this tree with 37 rows, and the test enum holds exactly the five ids.
- PostgreSQL check: `postgres-lane.sh lane` runs the task with `exec "$@"`, which keeps the environment. So on CI `GITHUB_ACTIONS` is set and the figure is compared; `KPI_AGAINST=HEAD^1` with `fetch-depth: 2`.
- Stale measurements: the check compares commit and CI run id, and `within.sh` rewrites its file on every run before `record` reads it.
- Malformed WITHIN_RECORD: an empty file or a non-integer is refused. A 0 or a negative value fails improved-not-taken on CI.
- JUnit: an empty file, a cut tag, a cut comment, a missing time and a time like `1e3` are all refused. An escaped `<testcase` inside a test's output is not counted.
- Wrong profile: the list and the run both use the default profile, CI sets no `NEXTEST_PROFILE`, and no `cfg_attr(..., ignore)` depends on the build host.
- A truncated or non-JSON nextest list is refused.
- The implementor's log shows that one more `#[ignore]` gives "worse" for both counts.

**6. Paths written outside the worktree**
- <local path>
- <local path>
- <local path>
- <local path>
- Already deleted: `.../kpitest/table-work/` and `.../kpitest/envprec/`.

```findings
- file: ess/kpi/test.json
  line: 32
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the step band is widened from the catalogue's 25 % to 27 % with no decision, and check:kpi does not stop it because the compared revision has no test baseline
- file: crates/spindle-kpi/src/baseline.rs
  line: 251
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: pre-existing
  message: seed writes a band wider than the catalogue's without authorized_by when the figure has no baseline entry yet, against its own doc at lines 205-207
- file: crates/spindle-kpi/src/measure/nextest.rs
  line: 40
  category: boundary
  severity: warning
  verdict: INFEASIBLE
  origin: introduced
  message: a test left out for a reason other than ignored, such as the default-filter, is counted as neither run nor skipped, without a refusal
- file: crates/spindle-kpi/src/measure/nextest.rs
  line: 24
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the suite status is never read, so a binary of status skipped adds no tests and the rest of the list is counted
- file: crates/spindle-kpi/src/measure/junit.rs
  line: 87
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a report cut after a whole testcase is read as complete, because the tests= header and the closing tag are not checked
- file: Taskfile.yml
  line: 96
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a WITHIN_RECORD set in the shell overrides the task env and nothing deletes target/kpi/within first, so a leftover file can be recorded under the new HEAD
```
