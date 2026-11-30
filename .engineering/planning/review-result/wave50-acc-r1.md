---
format: aep.planning-md/3
id: review-result:wave50-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
needs-revision

Eight findings. Seven are on U1 and U2 acceptance text, and one is a timing claim in U1. Each is a claim that has no case, or a case that does not separate before from after.

story:run-reads-cloudspec-events-environment — `the_state_flag_wins_over_the_variable` passes before the work. Before, the variable is ignored, so `--state <a>` already creates `board.sqlite` in `<a>` and leaves `<b>` empty. The case does not say so, unlike the memory-binding case a few lines below it, which does — w50/plan/s1-acceptance.md:36-37
story:run-reads-cloudspec-events-environment — D2 refuses the variables with `--stdin`, `--scenario` or `--component`, and the acceptance has a case only for `--stdin` (`the_variables_with_stdin_exit_2`); the other two flags are unchecked — w50/plan/s1-decisions.md:25-26 vs w50/plan/s1-acceptance.md:30-33
story:run-reads-cloudspec-events-environment — D2 promises three things that no case or unit test shows:
  - the default timeout of 2000 ms and that `_TIMEOUT_MS` reaches the call;
  - the 63-character limit on a consumer name (the unit list has `Audit`, `-a`, `a_b`, an empty name and `a,a`);
  - the single form with only one of `_URL` and `_EVENTS`, "the single form's two included". `a_consumer_without_its_events_exits_2` covers only `audit`.
  — w50/plan/s1-decisions.md:15-16, :23-24 vs w50/plan/s1-acceptance.md:28-30, :53-57
story:run-reads-cloudspec-events-environment — the bound "each ends well within 60 s" does not follow from the numbers given. A case that starts two runs at `STARTUP` 30 s each and waits `DELIVERY` 10 s at several points can pass 60 s. The checkable statement is a measured time per case (AGENTS.md: a test over 5 s is named with its time), not the sum of the waits. The step is at 60.0 s of 120 s, and about fourteen process-starting cases are added with no stated added time — w50/plan/s1-acceptance.md:5-8
story:run-reads-cloudspec-events-environment — D6 (help, `deployment-targets.md`, the `[egress]` docs page) and the status-row update (`status.rs:503-508`, named in the scope) have no acceptance line except the `run --help` assertion. s3's acceptance does have one (the status row names the first case, and `task docs-check` passes). Without one, the docs claims in D6 can be dropped with nothing failing — w50/plan/s1-decisions.md:60-63, w50/plan/s1-scope.md:23-25 vs w50/plan/s1-acceptance.md:58-59
story:an-update-that-writes-the-identity-moves-the-row — the outcome claims the re-key holds "in the browser's IndexedDB store", but no case covers IndexedDB. The cases cover memory, SQLite and PostgreSQL. Either add a case or state that the claim rests on D1 A (no store change) and name nothing that checks it — w50/plan/s3-outcome.md:6-8 vs w50/plan/s3-acceptance.md:7-33
story:an-update-that-writes-the-identity-moves-the-row — D3 promises a transition: a concurrent creation of the new identity refuses the group, "the command is retried … it then answers the collision refusal". The only case is `a_concurrent_creation_of_the_new_identity_refuses_the_whole_group`, a store-level `commit_all` that passes before. Nothing observes the retry or the `taken` answer. `git grep` finds no `Conflict` handling in `crates/spindle-kernel/src/execute.rs`, so what retries is not shown. Either add a kernel-level case or drop the retry claim from D3 — w50/plan/s3-decisions.md:29-32 vs w50/plan/s3-acceptance.md:29-32
story:an-update-that-writes-the-identity-moves-the-row — the first case claims the carried `adversary_re_key` case checks "the memory and the SQLite store". At 1a38cf2f7 that case's `kernel()` builds only a `MemoryStore`. The plan does not say the carried case gains a SQLite run, and `a_re_key_survives_a_restart_on_sqlite` is a different case. As written, the SQLite half of the first case has no check — w50/plan/s3-acceptance.md:9-11 (the carried case: `crates/spindle-kernel/tests/spindle-kernel/adversary_re_key.rs`, `fn kernel()`, at 1a38cf2f7)

Read: both ids, with the plan files s1-{outcome,why,decisions,acceptance,scope}.md and s3-{outcome,why,decisions,acceptance,scope}.md in full (2 of 2). I also read the store drafts, the wave page, the approval draft and the earlier critic files. Checked in the tree at 49631a56b and 1a38cf2f7: the fixtures and test files the acceptances name, `cloudspec.rs`, the egress test helpers and bounds, the `execute.rs` supplied-instance branch, `deletes.rs`, the Taskfile lines, and the adversary fixture's commands and view names.

Not established:
- I did not run any case or the gate, so the "fails before" and "passes before" statements, the 54.2 s and 60.0 s timings, and whether `docs-check` verifies a status row's test name are unchecked.
- I did not check that the ESS 0.99.2 line references are exact.
- The store drafts of both stories still carry revision-1 text, not the plan files. The store's s1 acceptance still says "An event named both … exits 2", which D5 reverses. The store's s3 outcome still offers "or … refused as unsupported". The plan files need to be written into the store before a critic or reviewer judges the store.
- Out of my lane: the D3 retry design in s3, the CHANGELOG and status.rs sharing between the units, and whether the single form and the consumer-list form should be refused together. None of these set this verdict.

```findings
[
  {"file": "w50/plan/s1-acceptance.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: the_state_flag_wins_over_the_variable passes before the work (the variable is ignored, so --state already wins) and does not say so (w50/plan/s1-acceptance.md:36-37)"},
  {"file": "w50/plan/s1-decisions.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: D2 refuses the variables with --scenario and --component; only --stdin has a case (w50/plan/s1-decisions.md:25-26)"},
  {"file": "w50/plan/s1-acceptance.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: the default timeout of 2000 ms, the timeout reaching the call, the 63-character name limit and a half-set single form have no case or unit test (w50/plan/s1-acceptance.md:28-30)"},
  {"file": "w50/plan/s1-acceptance.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: the \"well within 60 s\" bound is not derivable from STARTUP 30 s, DELIVERY 10 s and two runs; the step headroom claim (60.0 s of 120 s) names no added time for the new cases (w50/plan/s1-acceptance.md:5-8)"},
  {"file": "w50/plan/s1-acceptance.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: D6 docs and the status row have no acceptance line beyond the help assertion, while s3 names its status row and docs-check (w50/plan/s1-acceptance.md:58-59)"},
  {"file": "w50/plan/s3-outcome.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:an-update-that-writes-the-identity-moves-the-row: the outcome claims the re-key holds in the browser's IndexedDB store and no case covers that store (w50/plan/s3-outcome.md:6-8)"},
  {"file": "w50/plan/s3-acceptance.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:an-update-that-writes-the-identity-moves-the-row: D3's conflict, retry, taken transition is not observed; the only case is a store-level commit_all that passes before, and execute.rs has no Conflict handling (w50/plan/s3-acceptance.md:29-32)"},
  {"file": "w50/plan/s3-acceptance.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:an-update-that-writes-the-identity-moves-the-row: the first case claims the memory and the SQLite store, but the carried adversary_re_key case builds only a MemoryStore and the plan does not extend it to SQLite (w50/plan/s3-acceptance.md:9-11)"}
]
```
