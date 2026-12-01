---
format: aep.planning-md/3
id: review-result:wave54-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 54 U2
relations:
- reviews: story:kpi-take-refuses-an-empty-measurement
revision: 1
---
unit: wave 54 U2 story:kpi-take-refuses-an-empty-measurement, unit commit 77a22d9f2; cases at ad5044eae (branch adv/w54-kpitake)
verdict: NEEDS-CHANGE
cases: executed 56→60, red 1
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 5 paths (scratch, listed in part 6)
needs-coordinator: none

1. `git --no-pager diff --stat 77a22d9f2` (only test files; no implementation file touched)

```
 .../tests/spindle-kpi/adversary_w54_u2.rs          | 224 +++++++++++++++++++++
 crates/spindle-kpi/tests/spindle-kpi/main.rs       |   1 +
 2 files changed, 225 insertions(+)
```

2. Cases added in `crates/spindle-kpi/tests/spindle-kpi/adversary_w54_u2.rs`, run alone first
   (`cargo nextest run --locked -p spindle-kpi --no-fail-fast -E 'test(adv_w54_u2)'`, 4 run, 1 failed, exit 100):

- `adv_w54_u2_take_on_an_empty_directory_keeps_the_refusal_of_a_baseline_that_does_not_parse` RED.
  Asserts what the story's Outcome and the new AGENTS.md row say ("decided after every document is
  read; a baseline that does not parse keeps its own refusal"): `check` on an empty directory with
  `{"id":"t.a","value":"ten"}` says `kpi/baseline/test.json` (passes), `take` does the same (fails).
  Red output, verbatim:
  ```
  panicked at crates/spindle-kpi/tests/spindle-kpi/support.rs:216:9:
  expected "kpi/baseline/test.json" in:
  kpi: refused: the measurement directory target/downloaded holds no measurement of a figure of lanes test; a directory downloaded for a run on a build node sits in the tree, outside target/ and outside every path .gitignore names (for example kpi-measured/ at the root, removed after the take): the build node receives the tree without either
  ```
- `adv_w54_u2_an_unknown_baseline_field_is_refused_for_the_field_not_for_the_empty_directory` GREEN.
  Shows `check.rs:425` (`tree.check("test").refused();`, no `says`, empty directory) now holds on a
  baseline that parses (exit 2 from the new refusal), so that line can no longer fail if the
  unknown-field refusal is lost; then pins the meant assertion: with `s.a` recorded, the entry with
  `"extra": 1` is refused and the output says `extra`.
- `adv_w54_u2_the_directory_boundaries_refuse_or_read_as_named` GREEN. Only `README.txt` and a
  hidden `.t.a.json`: refused, "holds no measurement"; a symlinked directory: read, closing line
  `kpi: take: linked: 1 figures of lanes test measured, 0 taken into the baseline`; a dangling link:
  "does not exist"; a regular file named as the directory: exit 2; a JSON file that is no
  measurement: exit 2 "no spindle.kpi.Measurement"; the baseline unchanged throughout.
- `adv_w54_u2_the_ci_call_shapes_on_the_committed_lanes_are_not_refused` GREEN. Copies the committed
  lane enums, catalogues and baselines (not stubs) and, on CI, records only what each job records
  before its call: `gate/ci`, `macos/ci`, `docs/docs`, `docs/ci`, `release/artefact`,
  `release-image/artefact`, `postgres/test`, `gate/runtime,test,build` (only
  `test.workspace.tests`). None exits 2.

3. Suite, after the cases exist:
   `cargo nextest run --locked -p spindle-kpi --no-fail-fast` → `60 tests run: 59 passed, 1 failed,
   0 skipped`, exit 100; the one failure is the red case above. Before-count from a second run with
   my file deselected (`-E 'not test(adv_w54_u2)'`): `56 tests run: 56 passed, 4 skipped`, exit 0.
   Slowest added case 0.2 s; step 0.45 s.

4. Findings (tree: 77a22d9f2 plus ad5044eae)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| 1 | crates/spindle-kpi/src/baseline.rs:95 | CONFIRMED | introduced | `take` decides the empty-directory refusal before it reads any baseline (`read_baseline` only in the write loop, :106), so on an empty directory a baseline that does not parse is reported as an empty directory; the story's Outcome and the new AGENTS.md `spindle-kpi` row claim the refusal is "decided after every document is read". Fix: read each lane's baseline in the first loop (before :95), or narrow the sentence to `check`. | `task kpi:take` with a wrong MEASURED on a hand-broken baseline; nothing found that builds it routinely, so severity warning, not blocker |
| 2 | crates/spindle-kpi/tests/spindle-kpi/check.rs:425 | CONFIRMED | introduced | the guard's second call asserts only exit 2 on an empty directory, which the new refusal now gives for any baseline, so the line passes without the unknown-field refusal it names. Fix: record `s.a` before it, or add `.says("extra")` (adversary case 2 holds the meant form). | the story names this guard as one that "passes unchanged"; the unit did not see that this call lost its meaning |

5. Attacked and not broken:
- check: directory with only another job's figure, another lane's figure, a stray id; sampled-only lane off CI (refused, per D1 A); stale-only measurement (exit 1 `stale`, not refused).
- order: `--against` that does not resolve, an unparseable catalogue, enum or measurement, a `check` baseline that does not parse: each keeps its own refusal.
- CI shapes in ci.yml:154/:333, pages.yml:76/:89, release.yml:738/:740, Taskfile.yml:285 and `task check`: none refused on the committed lanes.
- exit codes: refusal goes through `main` as exit 2 with `kpi: refused:`; violations stay exit 1.
- symlinks, dangling links, a file as the directory, hidden and non-JSON files.
- the closing line: present on a no-change take, names the directory as given.
- vacuity: only check.rs:425 turns vacuous; other `.refused()` lines in take.rs are seed/reband, and `fails()` lines still need exit 1.
- adversary_w53_u2's added `assert_ne!(code, 2)` holds.
- Residue, judged and not filed: the refusal drops the other violations of the same call (a deleted lane's `baseline-worse-without-decision`, a stray id's `missing`) behind one exit-2 line. This is D2 A as written.

6. Paths written outside the worktree:
- <local path>
- <local path>
- <local path>
- <local path>
- <local path> (this report)

7.

```findings
- file: crates/spindle-kpi/src/baseline.rs
  line: 95
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: take refuses an empty directory before reading any baseline, so a baseline that does not parse is reported as an empty directory, against the "decided after every document is read" claim in the story and AGENTS.md
- file: crates/spindle-kpi/tests/spindle-kpi/check.rs
  line: 425
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the unknown-field guard asserts only exit 2 on an empty directory, which the new refusal now gives for a valid baseline too, so it cannot fail
```
