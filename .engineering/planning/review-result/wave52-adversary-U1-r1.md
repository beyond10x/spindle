---
format: aep.planning-md/3
id: review-result:wave52-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 52 U1
relations:
- reviews: story:kpi-build-figures
revision: 1
---
unit: wave 52 U1 of spindle, story:kpi-build-figures. Findings cover commit b9ad58dfe; my cases are commit ac6ef245c on branch adv/w52-kpibuild
verdict: CONFIRMED (two warnings, two notes, no blocker)
cases: executed 35→40, red 0
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory with 8 entries (part 6)
needs-coordinator: my 5 cases raise `test.workspace.tests` (exact, band 0) from 2751 to 2756, and I did not take that into `kpi/baseline/test.json`. Until it is taken, `check:kpi` fails "improved-not-taken". I did not run `task check`.

**1. Diff stat** (b9ad58dfe..ac6ef245c). Both paths are test files.
```
 .../tests/spindle-kpi/adversary_w52_u1.rs          | 243 +++++++++++++++++++++
 crates/spindle-kpi/tests/spindle-kpi/main.rs       |   1 +
 2 files changed, 244 insertions(+)
```

**2. Cases added** in `crates/spindle-kpi/tests/spindle-kpi/adversary_w52_u1.rs`. All five pass on the tree. Two of them fail on mutants of `lock.rs` that pass the unit's own cases.

| case | asserts | on the tree | M1 | M2 |
|---|---|---|---|---|
| `one_version_from_a_registry_and_from_git_is_held_twice` | `foo 1.0.0` from the registry and from git, plus a member and a path dep with no source: 5 packages, 1 duplicate `foo` | green | red | red |
| `lock_formats_1_3_and_4_count_alike` | lock versions 4 and 3, and format 1 with a `[metadata]` table, give the same counts | green | red | red |
| `an_empty_lock_is_refused_and_records_nothing` | an empty file is refused with "no [[package]]" and nothing is recorded | green | green | green |
| `a_lock_that_gains_a_second_version_fails_check_as_worse` | adding a second `syn` makes `check` report "worse" on both exact figures | green | green | green |
| `the_build_time_is_recorded_right_after_the_build_that_writes_it` | the record line comes right after the `--no-run` line, which starts with `rm -f`; a swapped copy and a copy without `rm -f` are refused | green | green | green |

Running the five cases alone on the tree, before the suite:
```
Starting 5 tests across 3 binaries (35 tests skipped)
PASS ... (5/5) ...   Summary 5 tests run: 5 passed, 35 skipped   exit 0
```

The mutants were built in a clone in scratch, after `eval "$(slot nodes route)"`; the clone is deleted. Filter: the unit's `measure::measure_lock*` cases plus mine.
- M1 removes the source from the "listed twice" key in `lock.rs:43`. The unit's 2 cases pass. Mine fail:
  `assertion left == right failed: kpi: refused: Cargo.lock: foo 1.0.0 is listed twice  left: 2 right: 0`
  Result: `7 tests run: 5 passed, 2 failed`.
- M2 counts a name once per distinct version (`lock.rs:31,46,50`). The unit's 2 cases pass, the same 2 of mine fail at `support.rs:216`, which checks the printed line. Result: `7 tests run: 5 passed, 2 failed`.

**3. Suite run**, after the cases existed:
```
cargo nextest run -p spindle-kpi --locked
  Starting 40 tests across 3 binaries / Summary 40 tests run: 40 passed   exit 0
cargo nextest run -p spindle-kpi --locked -E 'not test(/^adversary_w52_u1::/)'   (my 5 cases left out)
  Starting 35 tests across 3 binaries (5 tests skipped) / Summary 35 passed   exit 0
```
`cargo clippy -p spindle-kpi --all-targets --locked -- -D warnings` and `cargo fmt --check` are clean. The slowest case took 0.33 s.

**4. Findings** (all against b9ad58dfe)

1. **`crates/spindle-kpi/src/measure/lock.rs:43`** (mutant, note, CONFIRMED, introduced)
   - Measured: the comment at lines 19-20 says one version from two sources counts as a duplicate, but no case of the unit has such an entry. M1 and M2 both pass the unit's cases; my two cases above now catch both.
   - What reaches it: the real `Cargo.lock` has 13 git packages, but no name and version that appears from two sources.
2. **`Taskfile.yml:102-104`** (mutant, note, CONFIRMED, introduced)
   - Measured: the guard in `faults()` only checks that a record line exists somewhere in the step. A copy with the record line swapped above the `--no-run` line passes it.
   - Probe `guard-probe.sh`, using `faults()` copied verbatim: `faults on the swapped copy: []`.
   - With that order, a second local run would record the time the previous run left behind. On CI, a fresh checkout would fail loudly instead.
   - What reaches it: no edit does this today. My case `the_build_time_is_recorded_right_after_the_build_that_writes_it` now holds the order.
3. **`Taskfile.yml:123`** (judgement, warning, CONFIRMED, introduced)
   - Measured: `within.sh 600` starts its clock before `cargo`. On this host the cargo shim waits in the slot queue inside that call; my case run logged `slot: job 39077 waited 12s for a build slot`. The pool's 10-minute limit does not count queue time, but this bound does.
   - So story D1's claim that the bound "adds no new failure on the workstation" does not hold: a queue wait plus the build over 600 s now fails `task check` locally. Before this change that line had no bound.
   - What reaches it: `task check` on a busy pool. CI has no slot.
   - Possible fix (I did not apply it): D1 option B, recording the time without a bound, or a bound that leaves out the queue.
4. **`crates/spindle-kpi/src/main.rs:169`** (contract drift, note, INFEASIBLE, introduced)
   - Measured: the output line, the `--duplicates` help text (`main.rs:120`) and `ess/kpi/build.json:31` all say "names with more than one version". The code also counts one version from two sources, and then prints "1 names with more than one version: foo" for a name that has one version.
   - What reaches it: nothing found. The real lock has no such name.

**5. Attacked and could not break**
- **Seed:** I fetched the Gate job logs of the 20 runs from 46239153902 to 46380809662 with `gh` and measured from the `--no-run` task line to the next task line.
  - Median 122743, min 109648, max 170357. The baseline has 122744 / 109648 / 170358, a 1 ms rounding difference.
  - The window holds only the build, then about 0.2 to 1.3 s from cargo's "Finished" to task's next line.
  - 4 of the runs failed overall, but their Gate job passed (for 46380809662 the failure was macOS).
- **Lock counts:** 336 packages and 14 duplicates match my own count of `Cargo.lock`.
- **Failed build:** `within.sh` writes the file even when the build fails, but the task stops before the record line, and the next run's `rm -f` clears the file.
- **Wrong file:** the build time does not land in the test step's file; the unit's guard and my case both check this.
- **`writers::task_check_removes_measurements_first_and_checks_last`:** stays honest. `kpi:measure:build` sits third from last, and if it were dropped or moved, `check:kpi` would fail with "missing".
- **Dependency bump without `kpi:take`:** an exact figure that gets worse fails `check:kpi` (my syn case shows this), one that improves fails "improved-not-taken", and `scripts/changed-paths.sh` classifies `Cargo.lock` as code, so the gate runs.
- **Resolver change:** any change to `Cargo.lock` shows in the diff, and the exact band 0 fails it.

**6. Paths written outside the worktree**, all under `<local path>` (14 MB):
- `seed.sh`, `seed.out`
- `logs/` (20 CI Gate logs)
- `guard-probe.sh`
- `mutants.sh`, `mutants.log` (the mutant clone `mutant/` is deleted)
- `case.log`
- `commit-msg.txt`

The leak grep of the diff and the commit message found nothing. My lease on the worktree is released.

**7.**
```findings
- file: crates/spindle-kpi/src/measure/lock.rs
  line: 43
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: no case of the unit holds one version from two sources, so dropping the source from the twice-key or counting distinct versions passes its suite; adversary_w52_u1 now kills both
- file: Taskfile.yml
  line: 102
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the build-record guard of check:within_fails_over_its_bound only greps for the record line, so a copy recording before the --no-run build (a stale time on a second local run) passes it
- file: Taskfile.yml
  line: 123
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: within.sh 600 times the slot queue wait of the shimmed cargo, which the pool's 10-minute limit excludes, so a busy pool now fails task check locally, contrary to D1's no-new-failure claim
- file: crates/spindle-kpi/src/main.rs
  line: 169
  category: contract-drift
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: the output, the --duplicates help and the catalogue's measured_by say names with more than one version while the code also counts one version from two sources, which the real lock does not hold
```
