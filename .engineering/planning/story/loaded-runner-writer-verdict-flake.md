---
format: aep.planning-md/3
id: story:loaded-runner-writer-verdict-flake
kind: story
status: implemented
title: The loaded-runner writer case of the PostgreSQL job passes every CI run
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/adversary_w59_u2.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/main.rs
- confidence: cited
  path: crates/spindle-host/tests/spindle-host/postgres.rs
- confidence: cited
  path: kpi/baseline/test.json
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T20:33:26Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-12-01T20:33:26Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-12-01T22:23:09Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

`spindle-host` `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay`
decides its verdict from a fixed number of commands, whatever the runner's load. Twice it failed on
CI's PostgreSQL job with the same counts, and each time it passed when the job ran again:

- pull request 145, run 46382346285 attempt 1 (2026-11-30): 5 idle and 5 reading commands within
  the 8 s deadline, where each mode needs 10;
- pull request 160 (release 0.52.0), run 46728406441 attempt 1 (2026-12-01 19:46 UTC): the same
  message (`adversary_concurrent_reads.rs:372`), the case 8.184 s. The lane's parallel part then ran
  81.082 s of its 100 s.

After this story, the two PostgreSQL small-view cases write their 200 loans before the measurement
starts, in one write of the store (one append group). Their shared measurement checks that the
reader counts and lists the 200 loans before its deadline starts. It then runs every one of its 16
blocks, and asserts that every block ran. The 8 s of `SMALL_VIEW_WITHIN` now bounds the blocks of
one measurement and no longer covers the writing of the loans. The loaded case measures twice: once at `LOADED` and once at twice
`LOADED`. The case as it stands fails the second measurement on every machine, so this story's own
test shows that the new measure holds under load, with no CI re-run. A writer that pays for the read
still fails.

These stay as they are: the comparison (trimmed mean, at most 4 times plus 2 ms), `MIN_COMMANDS`,
`BLOCK`, `BLOCKS`, `LOADED`, `SMALL_VIEW_HELD` and `joins`. The change is test-only.

Every line reference is read at 3f2f1d45 (`wave/59`).

## Why

The operator's rule: a gate that fails on runner spread is a defect of the measure. Fix the measure
or the band. A re-run habit, a raised timeout, more shards or a longer wait is not a fix. This case
is such a defect: the runner's load decides how many commands it counts.

### 1. Where the 8 s go

- `small_view_not_paid_for` (`adversary_concurrent_reads.rs:405-416`) starts the deadline. It then
  calls `host.reset_to(world("held", 200, ..))` and runs `joins` under the same deadline (`:410`).
- The reset makes about 400 round trips one after another through the `Loaded` store: a `load` of
  each row to check it (`crates/spindle-host/src/host.rs:2033`) and a `commit` of each row
  (`:2081`). Before them it empties the store, scanning each entity and calling `forget_events`
  (`:2077`, `:2107`, `:3364-3389`).
  - Each round trip is floored at `LOADED`, 13 ms (`postgres.rs:324`, `:359-367`). The reset
    therefore takes at least 5.2 s.
  - Where the runner's own round trip t is longer than the floor, the floor adds nothing, and the
    reset takes about 400 × t.
- The blocks get what the reset leaves.
  - `joins` starts a block only while the deadline has not passed (`adversary_concurrent_reads.rs:312`,
    `:322`).
  - A block is 6 joins of about two round trips each (`:326-334`, `postgres.rs:445-446`), one of
    them untimed (`:326`). That is about 12 t a block, and about 192 round trips for all 16 blocks.
  - The switch wait (`:318-320`) waits, before each idle block, for the read the thread beside is
    running to end. That read is one statement through the store's own pool and is not floored
    (`postgres.rs:402-404`). It costs at most one read for each of the 8 idle blocks. The untimed
    command adds one join to each block. Neither is where the deadline goes.
- So the reset is about 400 of the case's 424 round trips when it runs 2 blocks.
  - The case's 8.184 s with 2 blocks gives about 19 ms a round trip. This is inferred: the run
    prints no round-trip time.
  - At the floor alone (13 ms), the reset leaves 2.8 s, room for about 17 blocks, so all 16 run.
  - At 19 ms, it leaves about 0.4 s: 2 blocks, the failure.
  - At 20 ms or more, the reset alone takes the 8 s, and no block starts.
- The case without the floor took 4.865 s on the same run (`reading_a_small_view_does_not_make_the_writer_pay`,
  PASS 60/233). For its roughly 592 round trips, that is about 8 ms each (inferred). The loaded
  case ran from 19:46:05.8 to 19:46:13.9, in the first 30 s of the lane.

The count of blocks is what is left of a fixed deadline after a setup whose time grows with load. It
falls from all 16 blocks to none between 13 and 20 ms a round trip.

The floor did not change this:

- 10 ms added on top of each round trip left one block each way (run 46235172258,
  `postgres.rs:322-323`).
- The floor of 13 ms replaced it so the case would not add load where the runner already has it.
  On a runner whose own round trip is slower than 13 ms, the reset still takes as long as that
  runner makes it.

Any deadline that also covers the setup flips the count at some load. Raising the deadline is
waiting longer.

### 2. What must stay caught

- The wave 40 U6 adversary (`postgres.rs:443-448`): a loaded runner keeps the verdict of a writer
  that does not pay. At 500 loans the reset took the whole deadline, and the case failed with 0 and
  0. This story's failure is the same one, at 200 loans and a slower round trip.
- The doc comment at `postgres.rs:125-128`: at 200 loans, the reviewed mutant cost 5.2 to 6.4 times
  its own time against the bound of 4 times plus 2 ms, and failed 3 runs of 3. In that mutant, each
  write copies every loan while a read runs. So the loans must be in the store while the joins run,
  and the bound does not widen.
- These cases hold the comparison and the count check themselves, and none of them goes through
  `small_view_not_paid_for`:
  - `adversary_w40_u6_a_writer_paying_five_times_its_time_for_each_read_fails`, the memory
    store's writer that pays (`adversary_concurrent_reads.rs:678-706`);
  - the minimum-count cases (`:575-632`);
  - the deadline cases of `joins` (`:434-467`, `:516-571`).

### 3. What the related stories set

- `story:small-view-writer-test-within-lane-bound`:
  - D1 A put the reset under the deadline, because 500 loans with no deadline took the case to
    15.7 s.
  - It set 200 loans and `MIN_COMMANDS` 10.
  - D3 A: too few commands fail the case and do not skip it.
  - This story keeps 200 loans, the minimum and the failure. It bounds the setup's cost by writing
    the loans in one group, instead of sharing the blocks' deadline with it.
- `story:postgres-lane-margin` and `story:postgres-lane-margin-ci`: the lane runs within 100 s and
  each test within 15 s (`Taskfile.yml:284-285`). At 2×`LOADED` the case's time stays under the
  15 s (Acceptance).
- `story:postgres-lane-lease-case-headroom` and `story:test-step-headroom`: a case near its bound is
  fixed by changing what it waits on. Raising a bound or waiting longer is not a fix.
- `story:kpi-sampled-band-holds-runner-spread`: a red caused by runner spread is answered by the
  measure or the band, not by a re-run. The earlier draft of this story accepted on 20 CI runs, which
  is a re-run habit. The draft's acceptance is replaced by a check that runs locally and gives the
  same result every time.

## Decisions

- D1 (default A): how the measurement stops depending on load.
  - A (default): the loans are written before the measurement starts. Each PostgreSQL builder
    writes them into the bare `PostgresStore` before the host takes it: `Store::commit_all` with 200
    `Write::Commit` changes, the same rows `reset_to` writes (`host.rs:2081-2088`: no expected
    version, no events). That is one append group and one transaction (`sqlite.rs:707-717`), not
    floored, whatever the runner's load.
    - The PostgreSQL cases call the measurement without the reset. The deadline starts once the host
      is open, so it covers the blocks alone.
    - At about 192 round trips, the blocks reach the 8 s only above about 40 ms a round trip. That is
      3 times `LOADED` and twice the failed run's inferred 19 ms, and at that load the lane's 15 s
      check fails the case anyway. Below it, the count is always 40 and 40.
    - The memory case keeps its reset of 20,000 loans under its 30 s (`IN_MEMORY`).
    - What `reset_to` does beyond writing rows, and what replaces each part when the host opens on a
      store that already holds them:
      - `hold()` and `publish()` (`host.rs:2052-2060`, `host/rows.rs:283-320`) give the readers
        the store's row counts and its reading handle only once the world is loaded. When the host
        opens, `Counted::new` (`host/rows.rs:246-267`) does the same; `host.rs:1340` calls it for a
        supplied store with its gate. It counts the rows from the store and publishes them with the
        same reading handle, behind the same gate a reset in place closes. So the reader starts at
        200 loans, as it does after the reset.
      - The row check (`host.rs:2022-2025`, `resting`) is replaced by the measurement's own check
        before its deadline starts. The reader counts `SMALL_VIEW_HELD` loans (`loans`,
        `adversary_concurrent_reads.rs:100-108`) and lists that many through the view
        `lending.loans.LoanCard` (`LOANS`, `:28`). So a write that landed nothing, landed in
        another component, or wrote rows the view cannot read fails before any block.
      - The mint (`host.rs:2049-2051`, `:2066-2069`, `Seeded::avoiding_identities`): the world has
        no mint, and the host opens with no seed and the random version 4 UUIDs
        (`host.rs:1459-1460`). So `reset_to` leaves the mint the host opened with. `Join` mints
        nothing anyway: its member's identity is its input
        (`tests/fixtures/rows/domains/loans.yaml:156-170`).
      - `reset_rows` only answers `Host::reset_changed_rows`, which no case here reads.
    - So the pre-write is equivalent for what the case measures, and it takes 400 round trips out of
      the case. B is kept as the fallback.
  - B: keep `reset_to`, outside the deadline, with the floor switched on only after it (a flag in
    `Loaded`). The reset still makes 400 round trips one after another, about 3.2 s at CI's
    inferred 8 ms, and the case without the floor stays near 5 s. This is the fallback if the
    mutant does not fail under A (Acceptance).
  - C: a longer deadline, fewer loans or a lower `LOADED`. That is a raised timeout, or a weaker
    case: 200 loans already brought the mutant's margin down to 5.2 times against a bound of about
    4.8 times.
  - D: count the server's work instead of timing it, as `crates/spindle-kernel/tests/spindle-kernel/postgres_reads.rs`
    does. The cost the reading contract forbids can be a copy in the process's memory, which no
    PostgreSQL counter sees.
- D2 (default A): how the robustness stays shown.
  - A (default): the loaded case measures twice, each on a fresh component: at `LOADED` (13 ms) and
    at `2 * LOADED` (26 ms). It adds no test, so `test.workspace.tests` and `test.workspace.skipped`
    in `kpi/baseline/test.json` do not move.
    - 26 ms is above the failed run's inferred 19 ms. The case as it stands fails it on any machine:
      its reset alone takes 10.4 s of the 8 s.
    - The case takes about 2.5 s plus 5.0 s of floored round trips. That is under the 8.184 s it
      took on the failed run, and under the lane's 15 s.
  - B: a new ignored case at 26 ms. It moves `test.workspace.skipped` (`kpi/baseline/test.json:7-10`),
    outside this story's scope, and adds a case to the lane.
  - C: a sweep shown once, not kept. Nothing would then hold the property after the merge. The
    sweep is still run once as evidence (Acceptance).
- D3 (default A): the comparison.
  - A (default): kept: trimmed mean, at most `SLOWER` 4 times plus `SLACK` 2 ms, `MIN_COMMANDS` 10.
    Both failures were on the count, never on the comparison. When the floor is above the runner's
    round trip, idle and reading joins take the same time. On the run without the floor, idle and
    reading blocks alternate under the same load, and the case passed.
  - B: a median or a ratio of sums. No failure asks for it, and the mutant's margin was measured
    against the present comparison.
- D4 (default A): `CHANGELOG.md`.
  - A (default): one entry under a new `### Fixed` of `## [Unreleased]` (`CHANGELOG.md:7-36`). It
    says that the PostgreSQL small-view cases write their loans before the measurement and run
    every block, so the runner's load no longer decides their count, and that no product crate
    changes. The precedent is a test-only fix of the same family, `CHANGELOG.md:617-618`
    (`story:concurrent-reads-deadline-case-steady`). Gate fixes are listed under Fixed
    (`:57-66`).
  - B: no entry, as `story:small-view-writer-test-within-lane-bound` wrote it ("A test change writes
    no CHANGELOG entry"). The release gate of 0.52.0 went red on this case, so a reader of the
    release notes looks for it.

## Acceptance

Each test ends within 60 s. The lane's parallel part stays within its 100 s, and each lane test
within 15 s. The workspace test step stays within 120 s. No test reaches a network beyond the
loopback database, and none makes a model call. No test is added or removed.

- The shared PostgreSQL measurement, a helper beside `small_view_not_paid_for` in
  `adversary_concurrent_reads.rs` that both PostgreSQL cases call. In order:
  - Before its deadline starts, it asserts that `loans(&reader)` equals `held` and that
    `reader.list(LOANS)` answers `held` rows. A failure names both numbers and `held`.
  - It runs `joins` under a deadline of `within` from that point.
  - It asserts that each mode timed exactly `BLOCK * BLOCKS` commands (40), every block ran. A
    failure names both counts, the 40 and the deadline, as `assert_not_paid_for` does for
    `MIN_COMMANDS`.
  - It then calls `assert_not_paid_for` unchanged.
  - On success it prints one line to standard error: the loans held, both counts, the trimmed
    means of both modes and the time the blocks took. The sweep below reads that line, with
    nextest's `--no-capture`.
  - `MIN_COMMANDS`, `assert_not_paid_for` and the memory cases' path through
    `small_view_not_paid_for` keep their checks as they are.
- `spindle-host` `postgres::adversary_w40_u6_a_loaded_runner_keeps_the_verdict_of_a_writer_that_does_not_pay`
  (the name is kept):
  - It runs the shared measurement at `LOADED` and at `2 * LOADED`, each on a fresh component
    holding `SMALL_VIEW_HELD` loans written in one group before the host opens. Both pass.
  - Red before the change: the same two calls on the present helper (`reset_to` under the deadline)
    fail the 26 ms measurement with "0 idle and 0 reading". This is shown once on 3f2f1d45, and the
    output is quoted in the report.
  - Its time in the local lane's JUnit report is under 10 s and is named in the report.
- `spindle-host` `postgres::reading_a_small_view_does_not_make_the_writer_pay` (guard): it passes
  through the shared measurement, with its loans written in one group. Its local time and its
  printed line are quoted.
- A writer that pays still fails. This is shown once, then reverted, and is not a test:
  - The reviewed mutant of the reading handle (each write copies every loan while a read runs) is
    applied on the unit's tree.
  - `reading_a_small_view_does_not_make_the_writer_pay` then fails 3 runs of 3. The report gives
    each run's ratio of the reading mean to the idle mean, against 5.2 to 6.4 before.
  - If any run passes, the unit takes D1 B instead and shows the mutant again.
  - The loaded case is not required to fail the mutant: a floor above the mutant's cost hides it,
    as it does today.
- Load sweep, shown once and not kept: no CI run. The loaded case's floor is edited for the sweep
  and reverted, to 13, 19, 26 and 33 ms, three runs each, each run alone with `--no-capture`
  against the lane's throwaway cluster (`scripts/postgres-lane.sh run`). Each run stays under the
  60 s kill.
  - On the new measure, every run passes. Its printed line shows 40 idle and 40 reading commands,
    and the report quotes it.
  - On 3f2f1d45, the run at 19 ms is expected to fail naming fewer than 10 commands in a mode, as
    CI's two runs did. That would reproduce the CI failure locally.
  - Fallback, if all three base runs at 19 ms pass (the 19 ms a round trip is inferred from one CI
    run): 3f2f1d45 must then fail at 26 ms and at 33 ms, 3 runs of 3 each, with "0 idle and 0
    reading". Their resets alone are 400 floored round trips, 10.4 s and 13.2 s, past the 8 s, so
    on a machine whose own round trip is under the floor no block starts. The report says which
    floor first failed on 3f2f1d45.
  - The report lists each run's counts and time.
- Guards, unchanged and green, not ignored:
  - `the_blocks_stop_at_their_deadline`;
  - `adversary_w43_u3_no_block_begins_after_a_switch_taken_past_the_deadline`;
  - `too_few_commands_fail_naming_the_counts`;
  - `adversary_w40_u6_one_mode_short_of_the_minimum_fails_whatever_the_other_timed`;
  - `adversary_w40_u6_a_writer_paying_five_times_its_time_for_each_read_fails`;
  - `adversary_reading_a_small_view_does_not_make_each_write_copy_the_whole_store`;
  - `adversary_reading_the_events_does_not_make_each_command_copy_every_event_published`.
- `task check:postgres` passes locally on the lane's 4 pinned CPUs: within 100 s, each test within
  15 s. The report quotes the `within:` line and every lane test over 5 s with its time.
- The pull request's CI PostgreSQL job passes on its first attempt. No re-run is planned or counted.
  A red there is a defect of this story's measure and is answered by the measure.
- `CHANGELOG.md` has the entry (D4 A): `grep -n 'story:loaded-runner-writer-verdict-flake'
  CHANGELOG.md` prints one line, and that line lies between `## [Unreleased]` and `## [0.51.0]`,
  under a `### Fixed` heading. On 3f2f1d45 the same grep prints nothing.
- Guard: `git diff 3f2f1d45` (`wave/59`, the base this story's branch starts from) changes only the
  two test files and `CHANGELOG.md`. It does not change any of these:
  - `SLOWER`, `SLACK`, `MIN_COMMANDS`, `BLOCK`, `BLOCKS`, `IN_MEMORY` or `joins`
    (`adversary_concurrent_reads.rs:235-339`, `:357-363`, `:399-400`);
  - `LOADED`, `SMALL_VIEW_HELD`, the value of `SMALL_VIEW_WITHIN` or `Loaded`
    (`postgres.rs:135-139`, `:324`, `:352-441`);
  - `Taskfile.yml:284-285` or `.config/nextest.toml`;
  - `kpi/baseline/test.json`;
  - any file under `crates/*/src`.
- `task check` passes locally.

## Scope

Each line is **cited** (read at 3f2f1d45) or **inferred**.

- `crates/spindle-host/tests/spindle-host/adversary_concurrent_reads.rs`, cited:
  - `small_view_not_paid_for` (`:402-416`) stays the memory case's path (`:393-397`): reset, then
    `joins` and `assert_not_paid_for`, as now;
  - beside it, the shared PostgreSQL measurement (Acceptance): on a host that already holds `held`
    loans, it checks the reader's count and list of the loans, runs `joins` under a deadline
    starting after that check, asserts `BLOCK * BLOCKS` commands in each mode, calls
    `assert_not_paid_for` and prints its line. It reads `loans` (`:100-108`) and `LOANS` (`:28`);
  - `world` (`:76-97`) becomes `pub(crate)` or gains a sibling that answers the same rows as
    `Write`s, so the PostgreSQL builders write exactly what the reset writes;
  - read only: `joins` (`:254-339`), `trimmed_mean` (`:349-355`), `SLOWER`, `SLACK`, `MIN_COMMANDS`
    (`:357-363`), `assert_not_paid_for` (`:365-387`).
- `crates/spindle-host/tests/spindle-host/postgres.rs`, cited:
  - `host`, `host_on` (`:45-69`) and `loaded` (`:326-350`): a variant that writes the held loans
    through `Store::commit_all` on the bare `PostgresStore` before `Host::supplied`. `Loaded` (`:352-441`)
    is unchanged;
  - `reading_a_small_view_does_not_make_the_writer_pay` and its doc comment (`:117-133`), which
    describes the reset under the deadline;
  - `SMALL_VIEW_WITHIN`'s doc comment (`:138`): the bound of the blocks of one measurement, from
    the end of setup;
  - `LOADED`'s doc comment (`:316-323`): what the floor now loads;
  - the loaded case and its doc comment (`:443-453`).
- `CHANGELOG.md`: a `### Fixed` heading and one entry under `## [Unreleased]`, before
  `## [0.51.0]` (`:37`). Cited (D4 A).
- Read only:
  - `crates/spindle-host/src/host.rs:2009-2103`, `:3364-3389`;
  - `crates/spindle-kernel/src/sqlite.rs:691-717`, `crates/spindle-kernel/src/store.rs:42-56`,
    `:109-114`, `:414-416`;
  - `crates/spindle-kernel/src/postgres.rs:46`, `:1473-1487`.
  - All cited. That opening a PostgreSQL host does no work per stored row is inferred; the
    acceptance's times show it.
- Would collide with:
  - `CHANGELOG.md`, shared with U1 (`story:trace-nouns-specified`). U1 is already merged into
    `wave/59` at 3f2f1d45 and added its entry under `### Added` (`CHANGELOG.md:9-36`). This story's
    branch starts from `wave/59`, so its new `### Fixed` goes below U1's entry, before
    `## [0.51.0]` (`:37`), and the order is settled. Cited.
  - No product file. U1 touches neither test file. Any later unit of the wave that edits either
    test file shares it with this story.

## Not in this story

- `BLOCK`, `BLOCKS`, the untimed command a block and the switch wait in `joins`.
- The memory store's cases and their reset under `IN_MEMORY`.
- The value of `LOADED` and of `SMALL_VIEW_HELD`.
- The lane's bounds (`Taskfile.yml:284-285`), `.config/nextest.toml` and its test groups, and the
  band of `test.postgres.run_ms`.
- The PostgreSQL reading handle and every product crate.
- Other lane cases that share a deadline with a setup of their own. If one exists, it gets a story
  of its own.

## Delivered

Wave 59, unit U2, merged into wave/59 at 0fc22547 (unit 247a702e, adversary cases 83c19836 merged at 982cad3a, round 2 f4fc9a41). Both PostgreSQL small-view cases write their 200 loans in one group before the host opens, check that the reader counts and lists them before the deadline, and require all 40 commands per mode; the loaded case runs at `LOADED` (13 ms a round trip) and at twice it. The comparison's bound (4 times plus 2 ms), `BLOCK`, `BLOCKS` and `MIN_COMMANDS` are unchanged, and no product crate changed.

Measured locally, 3 runs per floor: on 3f2f1d45 the case passed at 13 ms and failed at 19 ms with 5 idle and 5 reading commands, the counts CI failed with on pull requests 145 and 160, and at 26 and 33 ms with 0 and 0; on the change all 12 runs passed with 40 and 40, the longest 6.5 s. A writer that loads every loan while a read runs fails 3 of 3 on both trees.

The adversary found that the pre-written group hides a writer whose cost grows with each write landed (F1): it passed the changed guard 3 of 3 and failed the base's 3 of 3. Its case `after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read` measures on a reset outside the deadline and fails that writer. Its case `with_2000_loans_held_a_writer_does_not_pay_for_a_read` fails a writer that scans every loan after a read, which the bound lets through at 200 loans before and after this change (F2). Round 2 names both in the doc comments and corrects the comments on the group's cost (F3): its rows' versions are read one by one, outside the deadline.

Changed from the plan, during the wave:

- Three lane cases and one workspace case of the adversary stay; the lane runs 236 tests, the workspace 2919 with 265 skipped.
- The count was 40 and 40 at round-trip floors up to 44 ms in the adversary's sweep, where the plan estimated about 40 ms.
