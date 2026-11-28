---
format: aep.planning-md/3
id: review-result:wave35-adversary-U3-r2
kind: review-result
status: active
title: Adversary, round 2, on wave 35 U3
relations:
- reviews: story:unknown-commit-in-seed-and-retries
revision: 1
---
```
unit: U3 story:unknown-commit-in-seed-and-retries, findings cover head 6cd72ad87 (d47016b58 + my test commit)
verdict: CONFIRMED (one red case, a note: a documentation page; the merged contract and behaviour held)
cases: executed 1050→1052, red 1
origin: introduced 1 / pre-existing 2 / undecided 0
wrote-outside-worktree: 8 paths in adv-scratch (listed in part 6)
needs-coordinator: none
```

The contract survived the merge, and so did U2's label vocabulary. The pool checks all passed: no drift in the generated types, the observe domain validates, every fixture validates, and `docs-check` is clean. `cli.md` has U1's `play --link-within` row and U3's new `--seed` text. The dead-letter listing an unknown commit produces reads into the regenerated Rust type with its `committed` mark. One text was missed in round 2: the status page's "Seed at start" row still defines `already_there` and `rejected` as they were before the story.

**1. Diff since d47016b58**
```
 crates/spindle-cli/src/seed/adversary_w35_u3.rs | 210 +++++++++++++++++++++++-
 1 file changed, 208 insertions(+), 2 deletions(-)
```
Only a test file. The 2 deleted lines are the module's two old `use` lines, replaced by wider imports. No case was removed.

**2. Cases added** (`<local path>`, commit 6cd72ad87)
- `the_dead_letter_listing_reads_as_the_generated_type_with_its_mark` (green, kept, 0.008 s):
  - It uses the `retry` fixture, where every write to the ledger's store ends unknown.
  - The `console::dead_letters` answer deserialises into `spindle_observe_api::DeadLetters` (which rejects unknown fields) and writes back to the same JSON.
  - The refused `record-filing` letter has no `committed` key. The unknown one has `committed` set to Unknown, and so do both `log-note` (`drop`) letters.
  - It fails if the generated type loses `committed` or the console stops writing it. The unit's own case only checks against the JSON schema.
- `the_status_row_of_the_seed_defines_its_counts_as_the_seed_page_does` (red, 0.005 s). Its first run, alone (`cargo test --locked -p spindle-cli --bin b10x-spindle -- seed::adversary_w35_u3::the_dead_letter_listing seed::adversary_w35_u3::the_status_row`):
  ```
  panicked at crates/spindle-cli/src/seed/adversary_w35_u3.rs:447:5:
  an earlier unknown-outcome entry's request id also makes an entry already there: | Execution | [Seed at start](...) | shipped | ... already there (an existing_instance: outcome, or a request id an earlier applied or already-there entry carried), refused (a declared refusing outcome) or rejected (the host or the kernel refused it before an outcome); ...
  test result: FAILED. 1 passed; 1 failed; ... finished in 0.00s
  ```

**3. Suite, run after the cases existed**
- `cargo nextest run --locked -p spindle-cli -p spindle-host --no-fail-fast` → `Summary [20.270s] 1052 tests run: 1051 passed, 1 failed, 129 skipped`, exit 100. The only failure is my red case. The 3 UI cases passed on this node this time.
- `cargo fmt -p spindle-cli --check` exit 0; `cargo clippy --locked -p spindle-cli --all-targets -- -D warnings` exit 0.
- `slot task check:the_generated_types_have_no_drift check:the_observe_domain_validates check:every_fixture_answer_validates_against_its_schema docs-check` exit 0 ("website: 3 generated files current").

**4. Judgement findings**
- `crates/spindle-docs/src/status.rs:488`, copied into `website/docs/status.md:77` and `website/data/status.json`: the seed row still says only "an earlier applied or already-there entry" and that rejected means "refused it before an outcome". It is the same drift round 2 fixed on five other surfaces. U3's diff made it stale, and the file is outside U3's scope. The fix is to change `status.rs`, then run `task docs-generate`. CONFIRMED, introduced, note. What reaches it: the public status page.
- `crates/spindle-cli/src/seed.rs:694`: the doc comment on `Seeding` says it holds "the request ids of the entries applied or already there". `submitted` now holds the ids of unknown-outcome entries too. CONFIRMED, pre-existing (the line is the same at base) but made stale by U3, note. No test, since it is an internal doc comment.
- `ess/domains/observe.yaml:886-889` (`RefusedBound`): the request record lists a bound command whose commit is unknown under `refused_bound` (`kind: "store"`), with no mark. The summary says "so nothing it would have written was written". The same text and behaviour are at base, where wave 34 already returned `StoreError::Unknown`, and it is outside the story's D1–D7. CONFIRMED, pre-existing, note. What reaches it: `run --observe` on PostgreSQL, through `GET /__spindle/requests`.

**5. Attacked, not broken**
- The merged `observe.yaml` and `console.yaml` hold only U3's hunks on top of U2's. The schemas and the Rust and TS types regenerate to the committed bytes.
- `[0.29.0]` in `CHANGELOG.md` is byte-equal to `origin/main`. U1, U2 and U3's bullets are under `[Unreleased]`.
- The `error` field of the unknown seed line is the error's name, `store`. The message carries the store's text, as the environment-and-admission page says.
- A bound command's unknown outcome cannot escape `attempt` as an outer `HostError`: the commit error stays inside `ExecuteError::Store`.
- `play --component` and the stdin run cannot get a PostgreSQL store, so their "did not run" lines are never hit by an unknown outcome.
- The unknown mark survives a reopened SQLite file: the unit's own `log_streams` case covers it.
- The texts of the design doc, the README, the `--seed` help, `health.rs`, the `SeedState` summaries and the environment-and-admission page agree with `Seeding::step`, `Seeding::new` and `submitted`.

**6. Paths written outside the worktree** (all in `<local path>`)
- `r2-gen-checks.log`, `r2-cli-alone.log`, `r2-suite.log`, `r2-fmt.log`, `r2-clippy.log`, `r2-commit-msg.txt`, `r2-append.rs` (a draft, never used)
- `<local path>` holds the harness's background-task output files.

**7. findings**
```findings
- file: crates/spindle-docs/src/status.rs
  line: 488
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the status page's "Seed at start" row still defines already_there and rejected without the unknown-outcome entry, red in seed::adversary_w35_u3::the_status_row_of_the_seed_defines_its_counts_as_the_seed_page_does
- file: crates/spindle-cli/src/seed.rs
  line: 694
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: the Seeding doc comment says `submitted` holds the ids of applied or already-there entries, but it now holds those of unknown-outcome entries too
- file: ess/domains/observe.yaml
  line: 886
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: a bound command whose commit is unknown is listed in a request record's refused_bound with no mark, under a summary saying nothing it would have written was written
```
