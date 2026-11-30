---
format: aep.planning-md/3
id: story:kpi-sampled-band-holds-runner-spread
kind: story
status: implemented
title: A sampled figure's band holds the runner spread its own seed shows
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
- depends_on: story:kpi-ci-job-figures
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-kpi-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-kpi-api/source.schema.json
- confidence: cited
  path: crates/spindle-kpi-api/types-report.json
- confidence: cited
  path: crates/spindle-kpi-api/types.rs
- confidence: cited
  path: crates/spindle-kpi/Cargo.toml
- confidence: cited
  path: crates/spindle-kpi/src/baseline.rs
- confidence: cited
  path: crates/spindle-kpi/src/lib.rs
- confidence: cited
  path: crates/spindle-kpi/src/main.rs
- confidence: inferred
  path: crates/spindle-kpi/tests/samples
- confidence: cited
  path: crates/spindle-kpi/tests/samples/kpi-18336e24e/ess-kpi-test.json
- confidence: cited
  path: crates/spindle-kpi/tests/samples/kpi-18336e24e/kpi-baseline-test.json
- confidence: cited
  path: crates/spindle-kpi/tests/samples/step-history-ms.txt
- confidence: inferred
  path: crates/spindle-kpi/tests/spindle-kpi
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/adversary_w51_u2.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/adversary_w53_u2.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/check.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/main.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/take.rs
- confidence: cited
  path: crates/spindle-observe-api/.ess-output/state.json
- confidence: cited
  path: crates/spindle-observe-api/source.schema.json
- confidence: cited
  path: crates/spindle-observe-api/types-report.json
- confidence: cited
  path: crates/spindle-observe-api/types.rs
- confidence: cited
  path: ess/domains/kpi.yaml
- confidence: cited
  path: ess/generated/jsonschema/.ess-output/state.json
- confidence: cited
  path: ess/generated/jsonschema/schema/types/spindle.kpi.BaselineEntry.schema.json
- confidence: cited
  path: ess/generated/jsonschema/schema/types/spindle.kpi.KpiBaseline.schema.json
- confidence: cited
  path: ess/generated/jsonschema/schema/types/spindle.kpi.Spread.schema.json
- confidence: cited
  path: ess/kpi/build.json
- confidence: cited
  path: ess/kpi/ci.json
- confidence: cited
  path: ess/kpi/docs.json
- confidence: cited
  path: ess/kpi/test.json
- confidence: cited
  path: kpi/baseline/build.json
- confidence: cited
  path: kpi/baseline/ci.json
- confidence: cited
  path: kpi/baseline/docs.json
- confidence: cited
  path: kpi/baseline/test.json
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: cited
  path: ui/src/api/generated/.ess-output/state.json
- confidence: cited
  path: ui/src/api/generated/source.schema.json
- confidence: cited
  path: ui/src/api/generated/types-report.json
- confidence: cited
  path: ui/src/api/generated/types.ts
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T11:51:36Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-30T11:51:36Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-30T17:58:18Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
## Outcome

A sampled key figure fails a Gate, PostgreSQL, docs or CI-job run only when its value lies outside
what the runners already showed for the same work, not on the next draw from the same runners.

- First, the story establishes from CI history whether the test step's median moved, and names and
  fixes the commit if it did (D1). Read at drafting: it did not move through a commit (Why § 1).
- `spindle-kpi seed` sets the band as one and a half times the seed's largest deviation:
  `percent = ceil(150 * max(max - median, median - min) / median)`. It refuses a file of fewer than
  20 runs (D3). `rules.rs` keeps its comparison: sampled figures are compared on CI only, in both
  directions.
- A new `spindle-kpi reband` (task `kpi:reband`) applies the rule to a figure's committed `spread`
  without new runs. When the band widens, it writes the decision into the baseline entry's
  `authorized_by` (D4, D5). Every committed sampled band is moved to the rule in this change: seven
  through `reband`, and the two with a spread of fewer than 20 runs through a fresh seed of 20 runs.
- This story owns the re-seed of `ci.gate.wall_ms` and `ci.docs.wall_ms`, which
  `story:kpi-ci-job-figures` (wave 53 U1) passes to it in its revision 8 (D6).
- A red `worse` on a sampled figure is answered by its band or its measure, not by a re-run. The
  repository's `AGENTS.md` says so.

Relations: `decomposes epic:kpi-ratchet`, `depends_on story:kpi-ci-job-figures` (D6). Every line
reference is read at 18336e24e (`wave/53` after U1's merge 2a63c06fc and the merge of `main` after
wave 52, 31bb3954b).

## Why

The operator, 2026-11-30: "a gate that fails on runner spread is a defect. Fix the measure or the
band, not a rerun habit."

The Gate of pull request 146 (run 46405613602) failed attempt 1 with `kpi: worse
test.workspace.step_ms: 103033 against the baseline 76299, lower is better, band 20601`. The band
is 27 %, the upper edge is 96900 and 103033 is over it. Attempt 2 passed at 89381 on the same
commit (ae6700500).

### 1. The test step's median did not move through a commit

The source is `gh` and the Gate logs' line `within: X s of 120 s` of the test step, together with
the per-test times of the same logs (nextest `PASS [ x s]` lines). One row is kept per Gate job:
an attempt that a re-run copied with the same time counts once. There are 99 jobs from 2026-11-28
04:53 to 2026-11-30 11:02 UTC, and each falls in exactly one group:

| group | runs | tests | n | median | lowest | highest |
|---|---|---|---|---|---|---|
| G1 | before the seed window (before 2026-11-29 04:36) | 2108-2345 | 44 | 66.1 s | 56.2 s | 93.7 s |
| G2 | the seed: `main` 46225534845 to 46351738469 | 2345-2680 | 20 | 76.3 s | 67.5 s | 96.5 s |
| G3 | the seed window's other runs: pull requests, and `main` run 46271427474 | 2366-2680 | 22 | 77.1 s | 68.0 s | 100.0 s |
| G4 | after the seed, wave 50 tree | 2721-2723 | 6 | 76.7 s | 75.4 s | 97.2 s |
| G5 | wave 51 and 52 tree | 2749-2756 | 7 | 85.2 s | 75.0 s | 103.0 s |

The seed window has 21 `main` pushes. Without 46271427474 (95e62ceed, whose Gate failed), the
other 20 give exactly the committed spread: median 76299, min 67520, max 96458. That run is
therefore placed in G3. This is inferred: the spread names only its first and last run.

The rise of the median to 85.2 s in G5 comes from the runners:

- The same tests run 20 to 30 % apart. 2723 tests: 75.4 s (release 0.44.0 pull request, run
  46381806041) and 97.2 s (`main` 98eb7255a, run 46387393288). 2749 tests: 75.8 s (release 0.45.0
  pull request, 46397903503) and 94.8 s (`main` bc9529cf7, 46404491632). One commit: 103.0 s and
  89.4 s (ae6700500, attempts 1 and 2).
- The step follows the total test time of its run: step divided by the sum of test durations is
  0.128 to 0.131 in all 55 jobs since the seed's first run. A slow run is slow on every heavy test.
  In attempt 1 against attempt 2, the 167 tests of at least 1 s took 573 s against 473 s.
- The old tests did not get slower. The tests that already ran at the seed's last run (bd2812367,
  2680 tests) summed 571-573 s in the two fast runs of G5, against 572-588 s in the fast runs of
  G4. The 69-76 tests added since then add 13.5-15.5 s of test time, about 2 s of step at the 0.13
  ratio. The lowest run per tree confirms it: 75.4 s in G4, 75.0 s in G5.
- 5 of the 7 runs of G5 ran on slow runners (their old tests summed 638-790 s) between 09:06 and
  11:10 UTC.

The two times for the rule "When a step got slower": 76.3 s (the seed's median, G2) and 85.2 s
(the median of G5). There is no commit between them that moved the work, so there is nothing to
bisect (D1).

The slow runners now take the step to 103.0 s of its 120 s budget, while the fast runners' lowest
is 75.0 s. The floor grew with the tests: 56.2 s in G1, 67.5 s at 2366 tests, 75.0 s at 2749.
This story does not change that (Scope, not in this story).

### 2. The band rule fails on its own population

`seed` (`crates/spindle-kpi/src/baseline.rs:238-245`) sets the band at the seed's largest
deviation. When the next run comes from the same population, the chance that it is the most
extreme of N + 1 runs on the side that set the band is 1/(N+1). On the other side the chance is
lower, because the band reaches past that side's extreme. Both sides together give at most
2/(N+1). Timings skew upward, so the worse side sets the band. One exception: PostgreSQL's band
was set by its lower side, so it fails as `improved-not-taken`.

A backtest on the 99 test-step times seeds from each 20 consecutive runs and checks the next run.
4 of 79 fall outside (5.1 %, all `worse`; 1/21 is 4.8 %). The same rolling seed with N = 10 leaves
11.2 % outside, and with N = 5 it leaves 18.1 %.

These are the sampled figures and their seeds (`ess/kpi/*.json`, `kpi/baseline/*.json`):

| figure | job | runs | band | per figure 1/(N+1) .. 2/(N+1) |
|---|---|---|---|---|
| `test.workspace.step_ms` | gate | 20 | 27 % | 4.8 .. 9.5 % |
| `test.workspace.slowest_ms` | gate | 20 | 74 % | 4.8 .. 9.5 % |
| `build.gate.test_build_ms` | gate | 20 | 39 % | 4.8 .. 9.5 % |
| `ci.gate.wall_ms` | gate | 20 | 15 % | 4.8 .. 9.5 % |
| `test.postgres.run_ms` | postgres | 20 | 23 % | 4.8 .. 9.5 % |
| `docs.page_check_ms` | docs | 15 | 1669 % | 6.2 .. 12.5 % |
| `docs.build_ms` | docs | 44 | 175 % | 2.2 .. 4.4 % |
| `ci.docs.wall_ms` | docs | 7 | 18 % | 12.5 .. 25.0 % |
| `ci.macos.wall_ms` | macos | 31 | 40 % | 3.1 .. 6.2 % |

Each Gate job compares the four `gate` figures, and fails on noise with a chance of 17.7 to 33.0
%. A pull request that runs all four jobs compares nine figures, and fails on noise with a chance
of 1 - Π(1 - p) = 39.1 % (one side) to 64.4 % (both sides).

Several bands were widened by hand, one second past their seed, instead of following their spread.
Wave 52 set the docs bands that way (`story:kpi-docs-figures`, 1185 ms and 77000 ms). U1 widened
its three CI bands by one second each (`CHANGELOG.md:34-35`).

### 3. What the factor buys

In the same backtest, a band of 1.25 or 1.5 times the reach leaves 0 of 79 outside. The largest
excursion seen is 1.25 times the window's reach. The table shows that N = 20 is the minimum:

| N | factor 1 | factor 1.5 | factor 2 |
|---|---|---|---|
| 5 | 18.1 % | 9.6 % | 5.3 % |
| 10 | 11.2 % | 3.4 % | 1.1 % |
| 20 | 5.1 % | 0.0 % | 0.0 % |

The bound this story states is at most 0.5 % per figure, so at most 4.4 % for a pull request that
compares nine figures. 0 of 79 has a 95 % upper bound of 3.8 %, so the history does not yet prove
0.5 %. The bound rests on the backtest and a tail argument. For a normal tail, the largest of 20
runs lies about 1.9 σ out on its side, so 1.5 times it is about 2.8 σ, which is 0.26 % per side.
The heavier tail of the runners, up to 1.25 times the reach, is why the factor is 1.5 and not
1.25.

## Decisions

- D1 (default A): how "the step got slower" is decided before any band changes.
  - A (default): runs are grouped by the test set they ran (G1-G5 of Why § 1). The work measure is
    the summed time of the tests the earlier group already ran, on that group's fastest runs. A
    rise beyond the added tests' own time names a commit range, which is bisected on `main`'s
    first-parent commits with that measure from the Gate logs. The report gives the two times, and
    the commit is fixed in this change before any band moves. Read at drafting: there is no rise,
    so there is no bisect.
  - B: bisect on the step's wall time directly. Telling a 2 s move from 20-30 % runner spread
    takes at least 5 Gate runs per bisect step.
- D2 (default A): the measure.
  - A (default): keep the wall time of the step. The 120 s budget is a wall-time bound, and the
    band now holds the runner spread.
  - B: divide by a runner-speed figure, such as the time of a fixed set of tests or a CPU probe.
    Step divided by test time is constant (0.128-0.131), so the result would measure parallel
    efficiency, not work. The reference set would also drift as tests change.
  - C: hold the summed test time from the JUnit report. It spreads the same way: 571-790 s on
    identical tests.
- D3 (default A): the band rule.
  - A (default): factor and minimum. `percent = ceil(150 * max(max - median, median - min) /
    median)`, in i128 as today (`baseline.rs:242-245`), and a refusal of fewer than 20 runs. The
    per-figure false-failure bound is 0.5 %, and per pull request it is 4.4 % for nine figures
    (Why § 3). The factor is a named constant beside `seed`.
    - A fixed margin (the reach plus k points) was weighed and not taken. Runner noise is
      multiplicative, and a fixed margin is too wide for `ci.gate.wall_ms` (15 %) and too narrow
      for `docs.page_check_ms`. The one-second widening of Why § 2 goes too: the factor covers
      whole-second spans, because every CI-job reach is at least 12000 ms.
    - It changes `seed` (`baseline.rs:204-245`): the percent, the refusal, and the doc text that
      states the rule.
    - It adds `reband` (D4). The comparison (`rules.rs:257-303`) and `band`
      (`crates/spindle-kpi/src/lib.rs:200-206`) stay unchanged.
    - Cost: the symmetric band also widens the improved side. `improved-not-taken` stops firing
      for `test.workspace.slowest_ms` (111 %) and `docs.build_ms` (258 %), whose lower edge goes
      below 0. A real regression smaller than the band surfaces at the next seed as a worse median,
      which needs a decision (`baseline.rs:257-262`).
  - B: a quantile rule with more seed runs. A band at a quantile that bounds the rate at 1 % needs
    about 100 runs per figure. The Gate's 99 runs cover 2.3 days, in which the step's floor went
    from 56 s to 75 s, so the window would mix trees. The docs, PostgreSQL and macOS jobs run
    less often.
  - C: compare against the median of the last k runs instead of one run. The check would need
    earlier runs' measurements (the jobs API with a token in the check step, or an artifact store).
    It would compare a change with runs of other commits. A median of k runs of the change's own
    commit costs k Gate runs per pull request.
  - D: only re-seed the band wider. The next seed has the same 1/(N+1). A re-seed that includes
    103033 sets the step near 35 %, and the next slow runner fails again at about 4.8 %. This is
    the habit the operator ruled out.
- D4 (default A): how the committed bands move.
  - A (default): `spindle-kpi reband --figure <id> [--authorized-by <id>]` (task `kpi:reband
    FIGURE=<id> [AUTHORIZED_BY=<id>]`) reads the entry's committed `spread` and writes the percent
    the rule gives into `ess/kpi/<lane>.json`.
    - It keeps `value` and `spread` byte for byte.
    - When the band widens, it needs `--authorized-by` and writes that id into the entry's
      `authorized_by` in `kpi/baseline/<lane>.json`. That is the only place `widened` reads a
      decision (`rules.rs:415-437`, `baseline.rs:257-266`). Without it, `reband` refuses and
      writes nothing, as `seed` does (`baseline.rs:251-256`, `:268-275`).
    - It refuses an exact figure, an entry without a spread, and a spread of fewer than 20 runs.
    - Seven figures move through `reband`: step 27 → 40 %, slowest 74 → 111 %, PostgreSQL 23 → 35
      %, test build 39 → 59 %, docs build 175 → 258 %, `ci.gate.wall_ms` 15 → 22 %,
      `ci.macos.wall_ms` 40 → 59 %. `ci.gate.wall_ms` keeps U1's committed seed of 20
      cache-restored `main` runs (`kpi/baseline/ci.json:4-14`).
    - Two figures are seeded fresh with `task kpi:seed` from 20 runs:
      - `docs.page_check_ms` (15 runs), from the Build documentation logs' `within` line;
      - `ci.docs.wall_ms` (7 runs), from 20 attempts of the Build documentation job of pull
        request 149 (`wave/53`), which the coordinator's re-run script collects in run
        46411284374. They are read with `scripts/kpi-ci-span.sh "Build documentation"
        46411284374/<attempt>...`, which keeps its rule of a full cache match. These are
        pull-request attempts, not the "last 20 `main` runs" of the epic's D2: the coordinator
        decided it, carrying U1's D12 forward. Build documentation runs share the concurrency
        group `docs-build-${{ github.ref }}` (`pages.yml:12-14`), so a push to `wave/53` can
        cancel a waiting attempt (coordinator's decision, round 3): nothing is pushed to
        `wave/53` until the 20 attempts are recorded, the seed counts only completed attempts that
        `kpi-ci-span.sh` gives a span, and the report names every cancelled or left-out attempt.
    - The release cache key (cited by the parallel-safety critic, round 2). Release 0.46.0 changes
      only the workspace crates' versions in `Cargo.toml` and `Cargo.lock`. rust-cache at
      6323deb sets manifest versions to 0.0.0 (`src/config.ts:182-183`) and drops lock packages
      without a source or checksum (`:234-236`). So the key does not change, and attempts made
      after `main` gains 0.46.0 still restore the same cache.
  - B: re-seed all nine from 20 fresh runs. Every median moves, a worse median needs a decision,
    and the step's window would include the slow hours of Why § 1.
  - C: edit the percents by hand. Nothing would hold them to the rule.
- D5 (default A): `AUTHORIZED_BY`.
  - A (default): every band the rule widens gets `approval-record:wave53-approval`, which is
    amended to name this story.
    - The id replaces the entry's `approval-record:wave51-approval` (step) or
      `approval-record:wave52-approval` (docs build). `widened` accepts only a decision that the
      compared entry does not carry (`rules.rs:433-437`).
    - `ci.macos.wall_ms` already carries the same id from U1. It still passes, because neither
      `HEAD^1` on the pull request nor `main` holds `kpi/baseline/ci.json`, so `widened` is not
      called for lane `ci` (`rules.rs:245-256`).
    - A fresh seed whose median is worse needs the same decision. A narrower band needs none.
  - B: one decision per figure.
- D6 (default A, the coordinator's decision): order and shared files with
  `story:kpi-ci-job-figures` (U1).
  - A (default): this story `depends_on story:kpi-ci-job-figures` and starts from `wave/53` after
    U1, at 18336e24e or later.
    - U1's revision 8 drops its D12 re-seed of the Gate and Build documentation from at least 5
      pull-request attempts and passes both entries to this story. `ci.gate.wall_ms` keeps U1's
      20-run `main` seed and is rebanded. `ci.docs.wall_ms` is seeded fresh (D4).
    - The pull request's own Gate attempts are reported beside the rebanded edges: 106819 for
      `test.workspace.step_ms` and 555100 for `ci.gate.wall_ms`. An attempt over either edge is a
      finding of this story.
    - Of U1's files, this story edits only these:
      - in `ess/kpi/ci.json`, the three `tolerance` lines (`:12`, `:22`, `:32`);
      - in `kpi/baseline/ci.json`, the `ci.docs.wall_ms` entry (`:29-39`) and the `authorized_by`
        of a widened entry (`:4-14`, `:16-27`);
      - in `scripts/kpi-catalogue.adversary-test.sh`, the percent column of rows 62-64;
      - in `CHANGELOG.md`, the sentence of U1's entry that calls the Gate and docs seeds
        provisional (`:35-37`), rewritten to the rebanded Gate and the 20-attempt docs seed, plus
        this story's own entry under `[Unreleased]`;
      - in `AGENTS.md`, the `spindle-kpi` row at `:43`. U1's text is at `:227-235`, and this
        story does not touch it.
    - Not touched: `.github/workflows/ci.yml`, `.github/workflows/pages.yml`,
      `scripts/gate-scripts.adversary-test.sh` and `scripts/kpi-ci-span.sh`. U1's `measured_by`
      texts and the table's other columns are U1's.
    - The `CHANGELOG.md` headings around a release are the coordinator's fixup at merge, not this
      story's. Release 0.46.0 (pull request 148) inserts `## [0.46.0]` under `[Unreleased]`.
    - Rows 56-59 and 74-75 of the table are this story's alone.
  - B: run beside U1 with no edge, ordered only by the branch point. Not taken: two items would
    own one baseline entry.

## Acceptance

Each line names a command or case and what it shows. Tests run under the 60 s bound per test, and
the test step stays within 120 s.

- The report places every Gate job read with `gh` (one per job, from the logs' `within: X s of 120
  s` line) in exactly one of the groups G1-G5 of Why § 1. It gives each group's n, test range,
  median, lowest and highest, and the total placed. The rows at drafting were 44, 20, 22, 6 and 7
  (99 placed). Jobs after 2026-11-30 11:02 UTC go into a group named by their test set. Under D1,
  the report then gives either "no commit moved the step", with the old tests' summed time on the
  fastest runs of G4 and G5, or the commit `git bisect` found, its two times and the fix in this
  change.
- A case in `crates/spindle-kpi/tests/spindle-kpi/take.rs` covers `seed` on 20 runs whose median
  is 100, max 120 and min 90. It writes `percent` 30 (ceil(150 × 20 / 100)), and the same 20 lines
  with max 120 and min 60 write 60. A file of 19 runs is refused with a message that names 20 runs,
  and the baseline and catalogue files stay byte for byte as they were.
- A case reads `crates/spindle-kpi/tests/samples/step-history-ms.txt`: the 99 Gate test-step times
  of Why § 1 in ms, one per line, in run order. It seeds from each 20 consecutive values with the
  crate's own band function and holds the next value. 0 of 79 fall outside, and with the old rule
  (factor 1) 4 of 79 fall outside. The case asserts no time. Its time is read from nextest's `PASS
  [ x s]` line for it in `cargo nextest run -p spindle-kpi`, which shows under 1 s.
- `reband` cases:
  - On a tree whose entry has spread `{runs 20, median 76299, min 67520, max 96458}` and catalogue
    `{ "percent": 27 }`, `reband --authorized-by D-9` writes `percent` 40. It sets the entry's
    `authorized_by` to `D-9` and leaves `value` and `spread` unchanged. In the catalogue, only that
    entry's tolerance changes.
  - Without `--authorized-by`, the same call is refused and writes nothing.
  - A spread whose rule gives a narrower band is written without a decision, and `authorized_by`
    stays unchanged.
  - It also refuses, writing nothing: an exact figure, an entry without a spread, and a spread of
    19 runs.
- A `check` case holds `test.workspace.step_ms` 103033 against the committed `ess/kpi/test.json`
  and `kpi/baseline/test.json`, read from the workspace root, on CI (`GITHUB_ACTIONS=true`). The
  other figures of job `gate` in lane `test` are recorded at their baseline values.
  - With the two files of 18336e24e (`git show 18336e24e:ess/kpi/test.json`,
    `git show 18336e24e:kpi/baseline/test.json`), it fails with `kpi: worse
    test.workspace.step_ms: 103033 against the baseline 76299, lower is better, band 20601`. The
    report shows this run.
  - With this change's files, it passes. At 106819 it still passes, and 106820 fails with `band
    30520`.
- Every sampled band follows the rule. `task kpi:reband FIGURE=<id>` run on each of the nine
  sampled figures leaves `git status --short` empty. The two fresh seeds included, every committed
  percent equals ceil(150 × max(max − median, median − min) / median) of its committed spread.
  `jq -r '.figures[] | select(.kind == "sampled") | "\(.id) \(.tolerance.percent)"'
  ess/kpi/*.json` prints step 40, slowest 111, PostgreSQL 35, test build 59, docs build 258,
  `ci.gate.wall_ms` 22 and `ci.macos.wall_ms` 59. `jq '.figures[] | select(.spread) |
  .spread.runs' kpi/baseline/*.json` prints no number under 20.
- `ci.docs.wall_ms` in `kpi/baseline/ci.json` has a spread of 20 runs whose `first_run` and
  `last_run` are attempts of run 46411284374. The report lists the 20 `<run>/<attempt>` lines
  that `task kpi:seed` read.
- Every entry whose band widened carries `approval-record:wave53-bands` in `authorized_by` (D5 as delivered; `approval-record:wave53-approval` was carried by `ci.macos.wall_ms` from U1).
  On the pull request, `spindle-kpi check --against HEAD^1` in the Gate, PostgreSQL, macOS and
  Build documentation jobs prints no `baseline-worse-without-decision`.
- The report lists each Gate attempt of pull request 149 that ran with this change. For each it
  gives `test.workspace.step_ms` from the log's `kpi: recorded test.workspace.step_ms` line against
  the edge 106819, and `ci.gate.wall_ms` against 555100. It names any attempt over an edge as a
  finding.
- Rows 56-59, 62-64 and 74-75 of the table in `scripts/kpi-catalogue.adversary-test.sh` carry the
  percents `ess/kpi/*.json` holds, and `task check:kpi-catalogue-adversary` passes.
- `ess/domains/kpi.yaml` `spindle.kpi.Spread` states the new rule and the 20-run minimum. The
  generated schemas that carry the text are regenerated, and the drift check in `task check`
  passes. The four files are `ess/generated/jsonschema/schema/types/spindle.kpi.Spread.schema.json`,
  `…KpiBaseline.schema.json`, `…BaselineEntry.schema.json` and
  `crates/spindle-kpi-api/source.schema.json`.
- `grep -n "kpi:reband\|150" Taskfile.yml AGENTS.md` shows the `kpi:seed` and `kpi:reband` tasks
  with the rule, and the `spindle-kpi` row of `AGENTS.md`. That row says that a `worse` of a
  sampled figure is answered by its band or its measure and not by a re-run.
- `grep -n "provisionally" CHANGELOG.md` prints nothing. The entry of `story:kpi-ci-job-figures`
  names the rebanded Gate band and the 20-attempt docs seed.
- `git diff --stat` against the unit's base lists none of these: `.github/workflows/ci.yml`,
  `.github/workflows/pages.yml`, `scripts/gate-scripts.adversary-test.sh`,
  `scripts/kpi-ci-span.sh` and `crates/spindle-kpi/src/rules.rs`.
- The report gives the false-failure probability per figure and per pull request, before and
  after:
  - before: 1/(N+1) .. 2/(N+1) per figure, and 39.1-64.4 % for nine figures;
  - after: the backtest's 0 of 79, and the stated bound of 0.5 % per figure and 4.4 % per pull
    request.
  It names every job re-run made for a seed, and no re-run answers a `worse`.
- `task check` passes. Its test step ends within 120 s and no test runs over 60 s. Each added
  test is timed, and any test over 5 s is named with its time.

## Scope

Every line reference is read at 18336e24e. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong).

- **Primary surface:** `crates/spindle-kpi/src/baseline.rs`, the rule in `seed` and a new
  `reband`. Cited.
- **Files:** `crates/spindle-kpi/src/baseline.rs`. Cited.
  - `Seed` `:166-174`; `runs` `:176-202` (the 20-run refusal goes after `:198-200`).
  - `seed` doc `:204-207`, median and reach `:227-245` (the factor at `:244`), refusal and
    `authorized_by` `:247-275`, entry and catalogue writes `:277-329`.
  - `set_tolerance` `:332-366`, which `reband` reuses.
  - `reband` writes the baseline entry's `authorized_by` through `write_baseline` `:161-164`.
  - The band computation becomes one public function that the history case calls.
- **Files:** `crates/spindle-kpi/src/main.rs`, subcommand `Seed` `:82-91` and its dispatch
  `:258-274`; `Reband` goes beside them. Cited.
- **Files:** existing tests that seed fewer than 20 runs. Cited.
  - `crates/spindle-kpi/tests/spindle-kpi/take.rs:93-176` (`seed_sets_median_spread_and_band`
    seeds 5- and 3-run files); it moves to 20-run files and the new percents.
  - `crates/spindle-kpi/tests/spindle-kpi/adversary_w51_u2.rs:108-136` (a 3-run seed).
- **Files:** new test files, inferred. The new cases go into an existing module of
  `tests/spindle-kpi/` (`main.rs`). `crates/spindle-kpi/tests/samples/step-history-ms.txt` is new.
- **Files:** `Taskfile.yml:588-593` (`kpi:seed`, the rule in its `desc` at `:589`), with
  `kpi:reband` after it. Cited.
- **Files:** `ess/domains/kpi.yaml:95-101` (`spindle.kpi.Spread` summary). Cited. Also the four
  generated files named under Acceptance, which are regenerated and not edited by hand. Cited by
  grep.
- **Files:** the catalogues, the `tolerance` line of each sampled entry. Cited.
  - `ess/kpi/test.json:32`, `:42`, `:52`; `ess/kpi/build.json:12`; `ess/kpi/docs.json:12`,
    `:22`; `ess/kpi/ci.json:12`, `:22`, `:32`.
- **Files:** the baselines. Cited.
  - `kpi/baseline/test.json:13-24` (step, `authorized_by` `:13`), `:26-36`, `:38-48`;
    `kpi/baseline/build.json:4-14`; `kpi/baseline/docs.json:4-15` (fresh seed), `:17-28`.
  - `kpi/baseline/ci.json:4-14` (`ci.gate.wall_ms`, no `authorized_by` yet), `:16-27`
    (`ci.macos.wall_ms`, `authorized_by` at `:16`), `:29-39` (`ci.docs.wall_ms`, fresh seed).
- **Files:** `scripts/kpi-catalogue.adversary-test.sh:56-59`, `:62-64`, `:74-75`. Cited.
- **Files:** `AGENTS.md:43`, the `spindle-kpi` row. Cited.
- **Files:** `CHANGELOG.md:35-37`, U1's sentence on the provisional seeds. Cited. This story's own
  entry goes under `[Unreleased]` (`:7`), inferred.
- **Read only:** cited.
  - `crates/spindle-kpi/src/rules.rs:245-256` (the compared revision), `:257-303` (the
    comparison) and `:415-477` (`widened`).
  - `crates/spindle-kpi/src/lib.rs:200-206` (`band`).
  - `scripts/kpi-ci-span.sh` (U1's span reader, used for the `ci.docs.wall_ms` seed).
- **Shared with `story:kpi-ci-job-figures` (U1), after it under D6:** `ess/kpi/ci.json` (tolerance
  lines only), `kpi/baseline/ci.json`, rows 62-64 of the catalogue table (percent column only),
  `CHANGELOG.md:35-37` and `AGENTS.md` (U1 at `:227-235`, this story at `:43`). Cited.
- **Not in this story:**
  - The test step's own headroom: slow runners take it to 103.0 s of 120 s, and its floor grows
    with the tests. A follow-up budget story covers it, drafted by the coordinator at the close of
    the wave; it is not part of this story.
  - A runner-speed measure (D2 B).
  - The `CHANGELOG.md` release headings (D6).
- **Confidence:** high for the `spindle-kpi` lines and the band numbers, which are computed from
  the committed spreads. Medium for where the new cases go. The rust-cache key lines of D4 are a
  critic's reading.
- **Would collide with:** any unit that touches `seed` or the `spindle-kpi` CLI, the tolerance or
  spread of a sampled figure, or the percent column of the catalogue table.

## Delivered

Wave 53, unit U2, merged into wave/53 at dd0b73bbc and 3babcb229 (unit 4b40a81b9, adversary merge 0d65b268d of 81eadd493, round 2 cda0e52a5, round 3 e0a153ab1), with the two docs seeds at afe9840fe. `spindle-kpi seed` sets a sampled figure's band to `ceil(150 * max(max - median, median - min) / median)` of its spread and refuses fewer than 20 runs; `spindle-kpi reband --figure <id>` (`task kpi:reband`) applies the same rule to a committed spread, writes `authorized_by` into the baseline entry when it widens, and both refuse a decision the entry already carries. All nine sampled figures follow the rule:

- moved by `reband` under `approval-record:wave53-bands`: `test.workspace.step_ms` 27 → 40 %, `test.workspace.slowest_ms` 74 → 111 %, `test.postgres.run_ms` 23 → 35 %, `build.gate.test_build_ms` 39 → 59 %, `docs.build_ms` 175 → 258 %, `ci.gate.wall_ms` 15 → 22 %, `ci.macos.wall_ms` 40 → 59 %;
- seeded fresh from attempts 1-20 of run 46411284374: `ci.docs.wall_ms` 84000 ms at 33 % (min 68000, max 102000), `docs.page_check_ms` 192 ms at 145 % (min 158, max 377).

D1: no commit moved the test step. Over 101 Gate jobs in five groups by test count, the step's median went from 76.3 s (the seed) to 85.2 s (2749-2756 tests); on the fastest runs the 2680 tests the seed ran sum 571-580 s in every group, and the tests added since add 13.4-14.3 s. The spread between runners on one commit is 20-30 %. Pull request 149's six Gate attempts on 18336e24e measured the step at 75.1, 100.6, 95.7, 99.2, 74.3 and 99.8 s: three failed the old edge of 96.9 s, all six are inside the new edge of 106.8 s; their Gate wall times (423, 487, 423 s where the span exists) are inside 555.1 s.

The adversary found two red cases: `reband` under a decision the entry already carries left a tree that `check` refuses against its start (the macOS wall figure carried the wave's approval from U1), and two committed bands were not yet the rule of a 20-run spread. Round 2 refuses a carried decision in `seed` and `reband` and moves every widening to `approval-record:wave53-bands`; the coordinator's seeds made the second case green.

Changed from the plan, during the wave:

- The widenings name `approval-record:wave53-bands`, not `approval-record:wave53-approval` (D5): a widening needs a decision the compared entry does not carry.
- Round 3: the wave 52 case that asks each docs band to cover its seed with one second of margin applies the margin only to a seed in whole seconds; the page check is seeded in milliseconds from the `within` line.
- The page check's median moved from 67 ms to 192 ms under the same decision: since wave 52 the timed span includes cargo's freshness check before the generator runs, so the old 15 runs time a smaller span.
- The history case also asserts the factor of 150, since a factor of 125 or more gives 0 of 79 on its own data.
- The test count is 2763 after the adversary's cases.
