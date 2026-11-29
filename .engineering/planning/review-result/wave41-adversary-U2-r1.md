---
format: aep.planning-md/3
id: review-result:wave41-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 41 U2
relations:
- reviews: story:admission-durations
revision: 1
---
unit: wave 41 U2, story:admission-durations, unit commit f9ce826c8 (base 8fd1321bd); cases committed as a2faeef3e on adv/w41-u2
verdict: CONFIRMED (2 note-level findings; no red case)
cases: executed 622→625, red 0
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 5 paths (part 6)
needs-coordinator: none

## 1. Diff

```
$ git --no-pager diff --stat f9ce826c8
 crates/spindle-cli/tests/spindle-cli/observe.rs | 83 +++++++++++++++++++++++++
 1 file changed, 83 insertions(+)
```

Test file only. Commit a2faeef3e, not pushed.

## 2. Cases added (`crates/spindle-cli/tests/spindle-cli/observe.rs`, end of file)

All three are green now and were green on their first run. None is a finding.

- `adversary_w41_u2_the_aggregated_mode_keeps_one_admission_sample_per_component`: with `--observe-series aggregated`, rally has one gauge sample for each of its 3 components, labelled `component`. Each sample is at least 1 µs, and a second scrape gives the same values.
- `adversary_w41_u2_a_reset_does_not_move_the_admission_gauge`: two `POST /api/reset` calls leave the gauge's series and values unchanged.
- `adversary_w41_u2_a_stepping_clock_neither_zeroes_nor_moves_the_admission_gauge`: with `--clock 2026-01-01T00:00:00Z`, every sample is at least 1 µs, so the time is measured on the monotonic clock and not on the stepped one. A `POST /api/clock` to 2026-06-01 does not move the gauge.

Run alone:

```
$ cargo nextest run --locked -p spindle-cli -E 'test(/adversary_w41_u2_/)'
    Starting 3 tests across 3 binaries (934 tests skipped)
        PASS [   0.050s] (1/3) spindle-cli::spindle-cli observe::adversary_w41_u2_the_aggregated_mode_keeps_one_admission_sample_per_component
        PASS [   0.051s] (2/3) spindle-cli::spindle-cli observe::adversary_w41_u2_a_stepping_clock_neither_zeroes_nor_moves_the_admission_gauge
        PASS [   0.107s] (3/3) spindle-cli::spindle-cli observe::adversary_w41_u2_a_reset_does_not_move_the_admission_gauge
     Summary [   0.108s] 3 tests run: 3 passed, 934 skipped
```

## 3. Suite (run after the cases existed)

```
$ sh scripts/within.sh 120 cargo nextest run --locked -p spindle-host -p spindle-ingress -p spindle-cli \
    -E 'package(spindle-host) or package(spindle-ingress) or (package(spindle-cli) and test(/^observe::/))'
    Starting 625 tests across 7 binaries (914 tests skipped)
     Summary [  18.257s] 625 tests run: 625 passed, 914 skipped
exit=0
```

The same filter with `and not test(/adversary_w41_u2_/)`: 622 run, 622 passed (33.8 s). That run is the source of the `before` count.

## 4. Findings (cover f9ce826c8)

| # | file:line | finding | verdict | origin | what reaches it |
|---|---|---|---|---|---|
| 1 | README.md:142 | The README says the families are those of `families.json` and then lists them. The list does not include the admission gauge, and the unit did not change the README. The list already left out `spindle_metrics_scrape_duration_seconds` before this unit, so it was not complete before either. The story's scope does not include the README. | CONFIRMED | introduced | A reader of the README's metrics paragraph. |
| 2 | crates/spindle-host/src/admission.rs:88 | Mutant the suite misses: if `started` were taken at `:96`, just before `insert`, instead of before `derive`, every test would stay green. The host test only checks `> ZERO`, and the CLI test gets the 1 µs floor. Nothing checks that the timed span covers derive and admit. No deterministic case can be written for this without a way to inject a slow derive. The code at f9ce826c8 is correct: the timer starts before `derive`. | CONFIRMED | introduced | No caller produces this. It only matters for a later edit that moves the start. |

## 5. Attacked and not broken

- Reset and reopen: `POST /api/reset` (`Host::reset_to`) does not admit again. `with_stores` is the only constructor of the `run` host (`serve.rs:557`). `stepping` and `seeded` move `self` and keep `durations`. Covered by the case in part 2.
- A component that fails admission: `admitting` returns `Err(Refusal)` and no host exists, so a partial gauge cannot happen.
- Series modes: there are only two, `per-command` and `aggregated`. There is no per-instance mode. `component` is kept in both (case in part 2).
- wasm: `cargo clippy --profile wasm-lint --target wasm32-unknown-unknown --no-default-features -p spindle-host -p spindle-ingress -p spindle-timer -p spindle-embed --lib -D warnings` with `clippy/wasm32` (std clock forbidden) passed with exit 0. `spindle_timer::Instant` is `web_time::Instant` on wasm. Only `with_stores` calls `admit_timed`, and wasm never reaches `with_stores`.
- The 8 `admit` call sites: the diff changes only `host.rs:1169` (`with_stores`). `admit` calls `admitting(.., false)`, and `bool::then` on `false` never calls `Instant::now`.
- Rounding: `admitted_us` rounds up with `div_ceil(1000)` and floors at 1. A u128 overflow saturates. A unit test pins it.
- Docs: `website/docs/concepts/observe.md` (table row and the sentence about series at start), `docs/design/observe.md` (22 families and the new bullet), `ess/domains/observe.yaml` and the CLI reference all agree with the code. `Host::component` (`play --component`) also writes no durations. The CHANGELOG does not mention that, and no observed run reaches it.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path>
- <local path> (this report)

## 7. Findings block

```findings
- file: README.md
  line: 142
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the README's list of the families of families.json does not name spindle_admission_duration_seconds, and the unit did not change the README
- file: crates/spindle-host/src/admission.rs
  line: 88
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: moving the timer start from before derive to just before insert leaves every test green, because only "> 0" and the 1 µs floor are checked
```
