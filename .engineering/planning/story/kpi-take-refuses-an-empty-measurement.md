---
format: aep.planning-md/3
id: story:kpi-take-refuses-an-empty-measurement
kind: story
status: implemented
title: kpi:take and kpi:check refuse a measurement directory that holds no figure of their lanes
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
- informed_by: story:kpi-release-artefact-figures
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-kpi
- confidence: cited
  path: crates/spindle-kpi/src/baseline.rs
- confidence: cited
  path: crates/spindle-kpi/src/lib.rs
- confidence: cited
  path: crates/spindle-kpi/src/main.rs
- confidence: cited
  path: crates/spindle-kpi/src/rules.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/adversary_w53_u2.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/adversary_w54_u2.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/check.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/empty.rs
- confidence: cited
  path: crates/spindle-kpi/tests/spindle-kpi/main.rs
- confidence: cited
  path: kpi/baseline/test.json
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T16:58:56Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "proposed", to: "active", at: "2026-11-30T16:58:56Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":4}}}
- {from: "active", to: "implemented", at: "2026-12-01T09:11:00Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":5}}}
---
# `spindle-kpi take` and `check` refuse a measurement directory that holds no figure of their lanes

## Outcome

`spindle-kpi take` and `spindle-kpi check` (so `task kpi:take` and `task check:kpi`) refuse with
exit 2 when the measurement directory does not exist, or holds no measurement of a figure the call
is about. The refusal names the directory, the lanes and, where given, the job. A take that finds
its figures prints one closing line, so a take that changes nothing still says what it read.

- The figures a call is about (D1):
  - for `check`: the figures of its job in each lane it holds, the set the loop at
    `crates/spindle-kpi/src/rules.rs:233-242` reaches, of either kind;
  - for `take`: the catalogue figures of its lanes, of its job when `--job` is given
    (`crates/spindle-kpi/src/baseline.rs:51-61`), of either kind.
- A lane the call does not hold refuses nothing and passes as today. That covers a lane without a
  baseline file (`rules.rs:189-224`, "not held") and a lane with no figure of the job. When no lane
  holds a figure of the job, the call refuses nothing.
- The refusal is decided after every document has been read. A baseline that does not parse keeps
  its own refusal (D2).
- The CI calls keep passing, because each holds at least one figure of its own job and lane:
  - the wall-time steps `check --job <job> --lane ci` (`.github/workflows/ci.yml:142-154`,
    `:321-333`; `.github/workflows/pages.yml:77-89`);
  - `--job docs --lane docs` (`pages.yml:74-76`);
  - `release` and `release-image` (`.github/workflows/release.yml:738-741`, the second only when
    the image ran);
  - the PostgreSQL run (`Taskfile.yml:285-286`);
  - `task check` (`Taskfile.yml:15` removes the directory, the test step records into it, and
    `:47` checks).
- The `--help` text of both commands, the refusal itself, `AGENTS.md` and the `Taskfile.yml` task
  descriptions say where a downloaded directory must sit for a run on a build node. It goes in the
  tree, outside `target/` and outside every path `.gitignore` names (D4).

Relations: `decomposes epic:kpi-ratchet`, `informed_by story:kpi-release-artefact-figures`. Every
line reference is read at 33363af34.

## Why

The problem was found while taking the release artefact baseline on wave 50's pull request.
`task kpi:take LANES=artefact MEASURED=target/kpi/release-measured` exited 0 and printed no line.
A build node receives the tree without `target/`, so the directory was empty there. A take that
silently writes nothing looks like a take that found nothing better, and the baseline stays as it
was.

What the two commands do today with such a directory, read at 33363af34:

- `read_measured` (`crates/spindle-kpi/src/lib.rs:300-307`) reads a directory that does not exist
  as one that holds nothing.
- `take` (`baseline.rs:40-150`) skips every figure without a measurement (`:62`) and writes no
  lane whose list is empty (`:96-99`). Its lines name figures, never the directory. An empty
  directory, a missing one, and one whose values all equal the baseline all exit 0 with no line.
- `check` (`rules.rs:144-306`) is not silent where a job holds an exact figure. Each one is
  `missing` (`:262-269`, exit 1), but the line names neither the directory nor the cause. It does
  pass with exit 0 in three cases:
  - where the job's figures in its lanes are all sampled and the run is off CI (`:257-261`, notes
    only);
  - where no lane holds a baseline (`:218-221`);
  - where the lanes hold no figure of the job (`:240-242`).
  The first of these is a call that compares nothing because its directory is wrong. The other two
  are legitimate and stay as they are.

## Decisions

- D1 (default A): which figures the directory must hold one of.
  - A (default): the figures of the call's job in the lanes it holds, as Outcome lists them, of
    either kind.
    - A sampled figure counts off CI too: a directory that holds none of the job's figures is
      wrong whether or not the run compares them.
    - A stale measurement counts as held: `stale` still reports it (`rules.rs:270-277`,
      `baseline.rs:73-95`).
    - Measurements of other lanes or jobs do not count. A docs directory passed to a Gate check is
      refused.
  - B: only the figures the call would compare (exact, and sampled on CI). An off-CI check of a
    lane whose figures are all sampled passes on an empty directory, as today. On CI and for exact
    figures, B is A.
  - C: refuse only a directory that does not exist or holds no `.json` file. This catches wave 50
    but not a directory of another job's figures. It also passes the Gate's `check --lane ci` on a
    directory that holds only `ci.docs.wall_ms`.
- D2 (default A): the refusal's form.
  - A (default): an error from `rules::check` and `baseline::take`, which `main` prints as
    `kpi: refused: …` and exits 2 (`crates/spindle-kpi/src/main.rs:303-312`).
    - The refusal is decided after the lane loop. A document that does not parse keeps its own
      refusal and message (`check.rs:405-438` holds that).
    - No violation line is printed beside it.
    - A check that today exits 1 with only `missing` lines because the whole directory is absent
      exits 2 with one line instead.
  - B: a seventh rule `empty` among the violations, exit 1. It would change `Rule`
    (`rules.rs:19-45`), the rule list of the test helper (`support.rs:169-190`) and every text that
    lists the six rules (`AGENTS.md:43`, `Taskfile.yml:560`). The directory is an input that is
    wrong, not a figure that moved, so this is not taken.
- D3 (default A): `take` names what it read.
  - A (default): `take` ends with the line `kpi: take: <dir>: <n> figures of lanes <lanes>
    measured, <w> taken into the baseline`. A take whose values equal the baseline then still prints
    a line naming its directory. That case is the other half of "silently writes nothing".
  - B: no closing line. Only the refusal is added.
- D4 (default A): where a downloaded directory sits, and what says so.
  - A (default): in the tree, outside `target/` and outside every `.gitignore` path, for example
    `kpi-measured/` at the root, removed after the take.
    - The build pool copies the tree to a node without `target/` and without ignored files
      (inferred from the pool's own documentation, not from this tree).
    - The `measured` argument's help of `check` and `take` (`main.rs:60-62`, `:75-76`) says so.
    - The refusal's message adds it as a hint.
    - The `spindle-kpi` row (`AGENTS.md:43`) says so, and so do the two take procedures of
      Publishing (`AGENTS.md:260-262`, `:362-365`).
    - The `kpi:take` and `check:kpi` descriptions (`Taskfile.yml:581`, `:560`) name the refusal.
  - B: the draft's wording, "outside `target/`" alone. An ignored directory outside `target/` is
    not copied to the node either, so it would refuse again.

## Acceptance

Each line names a test case in a new module `crates/spindle-kpi/tests/spindle-kpi/empty.rs` (in
the crate's one test binary, `tests/spindle-kpi/main.rs`), or a named guard. Each case works on a
temporary git repository under `CARGO_TARGET_TMPDIR` and makes no network request and no model
call. Each test ends within 60 s, and `cargo nextest run -p spindle-kpi` stays within 120 s. Each
added test is timed from nextest's `PASS [ x s]` line, and any over 5 s is named with its time.

- `take_refuses_a_directory_that_does_not_exist`:
  - Setup: lane `test` with an exact `t.a` in its catalogue and no baseline file.
  - `take --lane test --measured target/downloaded` exits 2, and its output says
    `target/downloaded`, `does not exist`, `test` and `build node`.
  - `kpi/baseline/test.json` does not exist afterwards.
  - Fails before: the call exits 0.
- `take_refuses_a_directory_without_a_figure_of_its_lanes`:
  - Each of these exits 2, names the directory and the lanes, and leaves `kpi/baseline/test.json`
    byte for byte as it was:
    - an empty directory;
    - a directory holding only a measurement of lane `runtime`;
    - `--job postgres` on a directory holding only the `gate` figure `t.a`.
  - Fails before: each call exits 0.
- `take_names_its_directory_when_nothing_changes` (D3): a take whose measured `t.a` equals the
  baseline exits 0 and prints `kpi: take: target/downloaded: 1 figures of lanes test measured, 0
  taken into the baseline`. Fails before: no line.
- `check_refuses_a_directory_that_does_not_exist`:
  - On a lane `test` holding an exact `gate` figure, `check --job gate --lane test --against none
    --measured target/downloaded` exits 2 and prints no `missing` line. Fails before: exit 1 with
    `missing`.
  - On a lane whose `gate` figure is sampled, off CI, the same call exits 2. Fails before: exit 0
    with the "compared only on CI" note.
- `check_refuses_a_directory_without_a_figure_of_its_job`:
  - Setup: lane `ci` holds the sampled `c.gate` (job `gate`) and `c.docs` (job `docs`), and the
    directory holds only `c.docs`.
  - On CI, `check --job gate --lane ci` exits 2 naming the directory, job `gate` and lane `ci`.
    Fails before: exit 1 with `missing c.gate`.
  - `check --job docs --lane ci` exits 0.
- `the_ci_call_shapes_hold_one_figure_of_their_job`, a guard of the calls in the workflows:
  - Setup: lane `ci` with `c.gate`, `c.macos` and `c.docs`; lane `docs` with two `docs` figures;
    lane `artefact` with a `release` and a `release-image` figure.
  - On CI each of these exits 0:
    - `--job macos --lane ci` on a directory holding only `c.macos`;
    - `--job docs --lane docs` and `--job docs --lane ci` on one holding the two docs figures and
      `c.docs`;
    - `--job release --lane artefact` on one holding only the `release` figure.
  - `--job release-image --lane artefact` on that directory exits 2. `release.yml:739-741` runs it
    only when the image ran. Fails before: exit 1 with `missing`.
- `check_passes_a_lane_it_does_not_hold`, a guard: on an empty directory, each of these exits 0
  as today:
  - `check --job gate --lane build`, where `build` has no baseline file ("not held");
  - `check --job macos --lane test`, where `test` holds no `macos` figure.
  The deleted-baseline case `check.rs:498-516` still fails with `baseline-worse-without-decision`
  and is not refused.
- `the_help_says_where_a_downloaded_directory_sits` (D4): `spindle-kpi take --help` and `check
  --help` each print `outside target/` and `.gitignore`. Fails before.
- The guard `check.rs:405-438` (`a_baseline_that_does_not_parse_or_holds_a_broken_spread_is_refused`)
  passes unchanged. Its first calls run on an empty directory and still say
  `kpi/baseline/test.json` and `min <= median <= max`.
- `adv_w53_u2_reband_under_the_decision_the_entry_already_carries_passes_check_against_its_start`
  (`adversary_w53_u2.rs:18-74`) records `s.m` 266000 before its check (after `:52`). It also
  asserts that the check exit code is not 2, so the case is not passed by the refusal. Without the
  record, the added assertion fails.
- `git diff --stat` against the unit's base lists none of `.github/workflows/ci.yml`,
  `.github/workflows/pages.yml` or `.github/workflows/release.yml`.
- `grep -n "build node" AGENTS.md Taskfile.yml` shows:
  - the `spindle-kpi` row (`AGENTS.md:43`);
  - both Publishing take procedures (`:260-262`, `:362-365`);
  - the `kpi:take` and `check:kpi` descriptions.
  Each of them says where the directory sits and that an empty or missing one is refused.
- `CHANGELOG.md` `[Unreleased]` gains a `### Changed` entry naming the refusal, the closing line of
  `take` and this story.
- `task check` passes on the change. Its `check:kpi` (`Taskfile.yml:47`) holds the directory the
  test step filled, the test step ends within 120 s, and no test runs over 60 s.

## Scope

Every line reference is read at 33363af34. Each line is **cited** (read in the tree) or
**inferred** (a reading that could be wrong).

- **Primary surface:** the measurement directory's refusal in `rules::check` and `baseline::take`.
  Cited.
- **Files:** `crates/spindle-kpi/src/rules.rs`. Cited.
  - `check` `:142-306`. The set of figures held is collected in the lane loop at `:233-242`. The
    refusal goes before `Ok(report)` at `:305`. The doc at `:142-143` names the new refusal.
- **Files:** `crates/spindle-kpi/src/baseline.rs`. Cited.
  - `take` `:36-150`: the doc `:36-39`, the set collected at `:51-62`, and the refusal after the
    lane loop and before the stale refusal `:89-95`. The closing line (D3) goes before `Ok(lines)`
    at `:149`.
- **Files:** `crates/spindle-kpi/src/lib.rs`. A shared refusal helper beside `read_measured`
  `:300-325`, which tells a missing directory from an empty one. `read_measured` keeps reading a
  missing directory as empty. Inferred.
- **Files:** `crates/spindle-kpi/src/main.rs`. Cited.
  - The header's list of refusals `:1-6`.
  - The `measured` help of `Check` `:60-62` and of `Take` `:75-76`.
  - The dispatch `:223-267` is unchanged; refusal and exit 2 come through `:303-312`.
- **Files:** tests.
  - New: `crates/spindle-kpi/tests/spindle-kpi/empty.rs`, with `mod empty;` in `main.rs:4-13`.
    Inferred.
  - Edited: `crates/spindle-kpi/tests/spindle-kpi/adversary_w53_u2.rs:52-73`, the record and the
    exit assertion. Cited.
  - Read and unchanged: `check.rs:318-367`, `:405-438` and `:444-517`, and `take.rs:28-92` and
    `:466-517`. Each records before it checks or takes. Cited.
- **Files:** `Taskfile.yml`, the descriptions of `check:kpi` (`:560`) and `kpi:take` (`:581`).
  Cited.
- **Files:** `AGENTS.md`, the `spindle-kpi` row (`:43`) and the Publishing take procedures
  (`:260-262`, `:362-365`). Cited.
- **Files:** `CHANGELOG.md` `[Unreleased]` (`:7`): a `### Changed` heading after `### Added`
  (`:9-32`). Cited.
- **Read only:** cited.
  - `.github/workflows/ci.yml:142-154`, `:321-333`; `.github/workflows/pages.yml:74-89`;
    `.github/workflows/release.yml:726-742`.
  - `Taskfile.yml:12-47` (`check`, `rm -rf target/kpi/measured/` at `:15`), `:262-286` (the
    PostgreSQL run's `check:kpi`).
  - `crates/spindle-kpi/tests/spindle-kpi/writers.rs:298-315`
    (`task_check_removes_measurements_first_and_checks_last`).
  - `seed` and `reband` (`baseline.rs:167` on) read no measurement directory and are not in this
    story.
- **Not in this story:** the workflows; the rules and their texts (D2 B); `seed` and `reband`; a
  `.gitignore` entry for the downloaded directory (D4 requires that it is not ignored).
- **Wave 54 neighbours:**
  - `story:test-step-headroom` re-seeds `test.workspace.step_ms` and may edit the slowest tests
    and `AGENTS.md`. It shares `CHANGELOG.md` `[Unreleased]` (separate entries), and `AGENTS.md:43`
    if it edits that row. Its `seed`/`reband` calls are untouched by this story. Inferred.
  - `story:front-ingress` (`crates/spindle-cli`, `crates/spindle-ingress`) and
    `story:committed-events-survive-restart` (`crates/spindle-channel`, `crates/spindle-host`,
    `crates/spindle-cli`, `website/docs/concepts`) share only `CHANGELOG.md` `[Unreleased]`.
    Cited from their scopes.
  - The coordinator joins the `[Unreleased]` entries at merge.
- **Confidence:** high for the `spindle-kpi` lines and today's behaviour, which are read from the
  code and the existing cases. Medium for D4: what a build node receives comes from the pool's
  documentation, not from this tree.
- **Would collide with:** any unit that touches `rules::check`, `baseline::take`, the `spindle-kpi`
  CLI help, the `spindle-kpi` row of `AGENTS.md`, or the Publishing take procedures.

## Delivered

Wave 54, unit U2, merged into wave/54 at c01610a62 (unit 77a22d9f2, adversary cases ad5044eae merged at 9f6e7dd63, round 2 babb56c8b). `spindle-kpi take` and `spindle-kpi check` refuse with exit 2, naming the directory and the lanes, a measurement directory that does not exist or holds no figure of the call's job in the lanes it holds; the refusal is decided after every catalogue and baseline is read, so a document that does not parse keeps its own refusal. A lane without a baseline, or without a figure of the job, is still not held. `take` ends with one line naming the directory and how many figures it read and took. The `--help` text, the refusal and `AGENTS.md` say a downloaded directory sits in the tree, outside `target/` and outside anything `.gitignore` names; the take in this wave's own unit ran that way from a `kpi-measured/` directory on the build node. A case runs every CI call shape of `ci.yml`, `pages.yml`, `release.yml` and the Taskfile on the committed catalogues; none is refused.

The adversary found one red case and one guard that could no longer fail: `take` refused an empty directory before it read the baselines, so a baseline that did not parse was reported as an empty directory; and `check.rs:425` asserted only exit 2, which the new refusal now gives for any empty directory. Round 2 reads every lane's documents before the refusal and makes the guard record a value and assert the message names the field.

Changed from the plan, during the wave:

- `take` now refuses a baseline that does not parse even in a lane it would not write.
- The adversary's file was formatted by `cargo fmt` in round 2.
- The test count moved in each unit; the wave's counts are taken once on the integration commit (27f749ad8).
