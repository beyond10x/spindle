---
format: aep.planning-md/3
id: review-result:wave35-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 35 U3
relations:
- reviews: story:unknown-commit-in-seed-and-retries
revision: 1
---
unit: story:unknown-commit-in-seed-and-retries; findings cover the unit branch at head cd47e8a08, plus my test commit 75640688c on top of it
verdict: CONFIRMED
cases: executed 1034→1041, red 0
origin: introduced 8 / pre-existing 0 / undecided 0
wrote-outside-worktree: 6 paths (part 6)
needs-coordinator: none

**1. `git --no-pager diff --stat cd47e8a08..HEAD`**
```
 crates/spindle-cli/src/seed.rs                     |   3 +
 crates/spindle-cli/src/seed/adversary_w35_u3.rs    | 247 ++++++++++++++
 .../fixtures/adversary-w35-u3/domains/desk.yaml    |  36 +++
 .../fixtures/adversary-w35-u3/domains/ledger.yaml  |  60 ++++
 .../tests/fixtures/adversary-w35-u3/system.yaml    |  57 ++++
 .../tests/spindle-host/adversary_w35_u3.rs         | 354 +++++++++++++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
```
One path is not a test file: `crates/spindle-cli/src/seed.rs`. It only gains `#[cfg(test)] mod adversary_w35_u3;` (3 lines with the blank line), as the brief allows. The seed takes a stub store only inside the crate, because `spindle-cli` is a binary crate. No implementation line changed.

**2. Cases added.** All are green now, and each is green on its first lone run. I found no red case: the code does what the story says on every path I tried.

The host cases are in `crates/spindle-host/tests/spindle-host/adversary_w35_u3.rs`. The fixture `tests/fixtures/adversary-w35-u3` is the filing system, with `record-filing` set to `on_failure: {escalate: {emits: filing.ledger.Stuck}}`.
- `an_escalating_binding_still_escalates_on_an_unknown_outcome` (D4 A): one attempt, marked unknown, one escalation `Published({"filing_id":"f-1"})`, no dead letter.
- `a_refusal_policy_whose_fallback_retries_stops_on_an_unknown_outcome`: on the `escalation` fixture, `ship-on-order` retries a Backend error 5 times, so the fallback really does retry. An Unknown error stops it at 1 attempt, with `exhausted` at 0 and the letter marked.
- `a_retry_that_meets_an_unknown_outcome_after_another_error_stops_there`: the errors run Backend then Unknown. Result: 2 attempts, `attempted` 2, `exhausted` 0, the letter marked with attempts 2.
- `a_replay_marks_its_new_letter_by_its_own_run`: a marked letter whose replay meets Backend is kept again unmarked, and the reverse also holds.

The seed cases are in `crates/spindle-cli/src/seed/adversary_w35_u3.rs`.
- `a_repeat_of_an_unknown_entrys_request_id_is_not_submitted_again`: 1 write, `already_there` 1, `rejected` 1, marker done 2 and rejected empty.
- `the_request_id_of_an_unknown_entry_is_remembered_across_a_restart`: the first start stops after entry 1. The resumed start does not submit the repeat and does not fail.
- `an_entry_rejected_before_whose_resend_is_unknown_is_not_sent_a_third_time`: the errors run Backend, then Unknown, then none. The marker's rejected list is `{1}`, then empty, and the third start sends nothing.

The lone runs printed `test result: ok. 4 passed; … 291 filtered out` (host) and `test result: ok. 3 passed; … 13 filtered out` (cli). Each case runs under 0.09 s.

Mutant probe, in a managed worktree `spindle-w35-u3-adv-mutants` at 75640688c, now finished and archived. I applied three mutants:
- `seed.rs:1009` also skips the request-id insert for `Became::Unknown`;
- `seed.rs:1016` keeps `rejected_at` for `Unknown`;
- `host.rs:2770` adds `.filter(|_| !unknown)` before escalating.

Result: `1041 tests run: 1035 passed (1 slow), 6 failed`. The 6 are my 3 cases plus the 3 known `ui/dist` cases. Every case the unit wrote stayed green under all three mutants: `unknown_retry`, `seed::tests`, `dead_letters` and the escalation cases. The failures read:
- `an escalated command is no dead letter left: Some(1) right: None`
- `the repeat is not submitted … left: 2 right: 1`
- `an unknown outcome is no rejection the marker keeps: Recorded { … done: 1, rejected: {1} }`

**3. Suite, run after the cases existed:** `cargo nextest run --locked -p spindle-host -p spindle-cli --no-fail-fast`
→ `Summary [30.598s] 1041 tests run: 1038 passed (1 slow), 3 failed, 129 skipped`, exit 100.
- The 3 failures are `deploy::the_ui_is_served_from_the_binary` and the two `observe_panel` cases, known red without `ui/dist`.
- The slow test is `adversary_processes::a_peer_that_never_listens_…` at 30.05 s. It is an existing test.
- The before count 1034 is this run minus my 7 named cases.
- `cargo clippy --locked -p spindle-host -p spindle-cli --all-targets -- -D warnings` exit 0. `rustfmt --check` passes on the new files.
- Commit 75640688c was made with `b10x-gates bot -- commit`. The privacy grep printed nothing.

**4. Findings** (tree cd47e8a08)

| file:line | category | verdict | origin | what was measured / what reaches it |
|---|---|---|---|---|
| crates/spindle-host/src/host.rs:2770 | mutant | CONFIRMED | introduced | The acceptance says D4 is held by "the existing escalation cases", but no case of the unit gives them an Unknown store, so suppressing escalation on unknown stays green. Reached by any `on_failure: escalate` binding on PostgreSQL. My kept case now covers it. |
| crates/spindle-cli/src/seed.rs:1009 | mutant | CONFIRMED | introduced | D5 says an unknown entry's request id is remembered, but no unit case observes that. Every unit seed case has one entry, and a restart rebuilds the ids from the marker. Reached by a seed file that repeats a request id. Now covered. |
| crates/spindle-cli/src/seed.rs:1017 | mutant | CONFIRMED | introduced | Clearing `rejected_at` for an Unknown resend is not observed by the unit, because its marker starts empty. Reached by an entry rejected at one start and unknown at the next, on `--state` or a lease. Now covered. |
| docs/design/spindle.md:443 | contract-drift | CONFIRMED | introduced | It still says "a refused attempt and one the kernel does not execute are both retried", and the dead-letter row at :426 does not list the mark. The Scope named this file "only if it states the retry rule", and it does state it. It was not updated. |
| website/docs/concepts/environment-and-admission.md:262 | contract-drift | CONFIRMED | introduced | "An entry that repeats the request id of a refused or rejected entry is submitted again" is false for an unknown entry, which the row at :260 counts as `rejected`. Its repeat is not sent and is counted `already_there`, which the row at :258 does not name (shown by my kept case). `cli.rs:545` has the same gap. |
| crates/spindle-ingress/src/health.rs:56 | contract-drift | CONFIRMED | introduced | The doc of `SeedProgress::rejected` still says "Entries that did not run", while `observe.yaml`'s `SeedState.rejected` was changed. |
| crates/spindle-cli/src/cli.rs:547 | acceptance | CONFIRMED | introduced | The `--seed` help still reads "rejected (it did not run: …; or its store could not say …)", so the unknown case sits under "did not run". The acceptance said the new sentence replaces that as the whole meaning of `rejected`. |
| crates/spindle-cli/src/seed.rs:1144 | judgement | CONFIRMED | introduced | The unknown line's `error` field is `error.to_string()`, the full eventlog text. Every other rejected line carries the name (`kind()`, `store`), and the help at `cli.rs:550` says "error name". A consumer that filters on `error` sees two shapes. |

**5. Attacked and could not break**
- The retry stops at the first Unknown under both `on_failure: retry` and a per-refusal policy's fallback.
- `exhausted` is never counted for an unknown outcome.
- The mark follows the last attempt, through replays in both directions.
- Escalation still fires on an unknown outcome.
- The marker records an unknown entry done, and a restart neither re-sends it nor fails.
- The SQLite and PostgreSQL `LogStore` keep the letter as serde JSON, so the mark persists. An older binary ignores the key, because `DeadLetter` has no `deny_unknown_fields`.
- Ticks run with no route, so they never retry.
- Nothing in `ui/src` consumes `ReplayResult` or `DeadLetter` outside the generated files.

**6. Paths written outside the worktree**
- <local path> (diff.txt, host-alone.log, cli-alone.log, suite.log, clippy.log, mutants.log, commit-msg.txt)
- <local path> (managed probe tree, finished; gc removes it)
- <local path> (archive of the three mutants)
- <local path> (tempdirs from the seed unit cases; inside the worktree, already ignored)

**7.**
```findings
- file: crates/spindle-host/src/host.rs
  line: 2770
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'no case of the unit observes D4 (escalation on an unknown outcome); a mutant suppressing it passed the unit''s suite and fails adversary_w35_u3::an_escalating_binding_still_escalates_on_an_unknown_outcome'
- file: crates/spindle-cli/src/seed.rs
  line: 1009
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'remembering an unknown entry''s request id within a start is unobserved by the unit; a mutant dropping it passed and fails seed::adversary_w35_u3::a_repeat_of_an_unknown_entrys_request_id_is_not_submitted_again'
- file: crates/spindle-cli/src/seed.rs
  line: 1017
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'clearing rejected_at when a previously rejected entry''s resend is unknown is unobserved by the unit; a mutant keeping it passed and fails seed::adversary_w35_u3::an_entry_rejected_before_whose_resend_is_unknown_is_not_sent_a_third_time'
- file: docs/design/spindle.md
  line: 443
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the design doc still states every non-executed attempt is retried and lists dead-letter fields without the unknown mark, though the Scope named this file for exactly that rule'
- file: website/docs/concepts/environment-and-admission.md
  line: 262
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: 'the page says a repeat of a rejected entry''s request id is submitted again, false for an unknown entry counted rejected, whose repeat is counted already_there, which the already_there row does not name'
- file: crates/spindle-ingress/src/health.rs
  line: 56
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'SeedProgress::rejected is still documented as entries that did not run, while observe.yaml''s SeedState.rejected now includes unknown outcomes'
- file: crates/spindle-cli/src/cli.rs
  line: 547
  category: acceptance
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the --seed help keeps the unknown case under "rejected (it did not run: …; or …)" instead of replacing "did not run" as the whole meaning of rejected, as the acceptance asks'
- file: crates/spindle-cli/src/seed.rs
  line: 1144
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: 'the unknown seed line''s error field is the full error text while every other rejected line and the help''s "error name" carry the kind (store)'
```
