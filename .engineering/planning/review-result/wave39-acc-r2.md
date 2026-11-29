---
format: aep.planning-md/3
id: review-result:wave39-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 39
relations:
- reviews: story:process-tests-hold-their-ports
- reviews: story:stdin-sigterm-cleanup-steady
- reviews: story:feed-wait-under-load
- reviews: story:store-and-kernel-durations
- reviews: story:readiness-test-steady-under-load
revision: 1
---
needs-revision

Per story:
- story:process-tests-hold-their-ports: approve
- story:stdin-sigterm-cleanup-steady: needs-revision, one warning
- story:feed-wait-under-load: needs-revision, one warning
- story:store-and-kernel-durations: approve
- story:readiness-test-steady-under-load: approve
- story:request-histogram-operation-labels (draft): approve
- story:admission-durations (draft): approve

All paths are relative to `<local path>`.

Round 1 findings, by story. A finding counts as resolved when the story now has a checkable bullet for it.

**process-tests-hold-their-ports**
- **Unnamed waits:** the "Accepted additions" section (`:53-67`) now lists them, and I checked every cited line against `processes.rs` and `adversary_processes2.rs`. It sets a compile-time sum assert under 60 s and lowers the 60 s player deadline at `:380`. Resolved.
- **Held-until-bind check:** `a_child_binds_its_case_host_while_the_port_is_held` is now named per file (`:42-46`). Resolved.
- **Load of 40 or more:** replaced by 20 runs in a row through the pool with `uptime` recorded, and no load threshold (`:50`, D5). Resolved.
- **New findings:** none.

**stdin-sigterm-cleanup-steady**
- **Missing transition (was a blocker):** `:49-53` now requires red on the unchanged `main.rs` in at least 1 of 50 pool runs. At 0 of 50 it takes D2 B, a test-only pause read from an environment variable, so the red is deterministic. The fix lands only after a red. Resolved.
- **Random delays:** fixed delays are listed in the test, no randomness, and "under load" is gone (`:46-48`). Resolved.
- **Signal before the handler thread:** declared out of scope in the Outcome (`:26-28`). I read `main.rs:1020-1030`: `Signals::new` registers synchronously at `:1022`, before the printed line. A signal after the printed line is therefore covered. Resolved.
- **Three outcomes in one bullet:** exit 143 and the doc comment moved to "Accepted additions"; the 20 of 20 run is its own bullet (`:58`). Resolved.

**feed-wait-under-load**
- **No ceiling:** the 120 s ceiling and its test `a_feed_read_fails_at_its_ceiling_while_an_older_transaction_stays_open` are added (`:29-30`, `:59-60`). Resolved.
- **Unnamed error text and write versus any transaction:** the tests check substrings, the Outcome says "an older transaction", and the acceptance test opens a write transaction (`:52-54`, `:109-111`). Resolved.
- **New findings:** the citation `:73-74` is wrong (below).

**store-and-kernel-durations**
- **Admission label:** admission left the story, and the empty-`domain`/`name` bullet now covers the three families that carry them (`:88-89`). Resolved.
- **Record::Decided without a bullet:** `a_command_decision_is_recorded_with_its_start` is added (`:80-82`). Resolved.
- **Byte-for-byte test location:** `metrics.rs:1004` is correct, and the story states it passes unchanged (`:92-94`). The test uses a fixed sample list, so the new families do not enter it. Resolved.
- **"A command that makes few appends":** now exactly 2 appends of 50 ms, store `_sum` at least 100 ms, and decision `_sum` below it (`:73-76`). Resolved.
- **Documents unspecified:** each document's content is named (`:95-99`). Resolved.
- **New findings:** none. The cited tests exist in `metrics.rs` and `observe.rs`, and the new tests are new, so they fail before the work.

**readiness-test-steady-under-load:** the HEAD change touched plan files only. The round 1 approve stands. I did not re-open `seed.rs`.

**request-histogram-operation-labels (draft):** `a_console_request_has_an_empty_name` is added (`:124-125`). I checked the cited lines `observe.rs:457`, `adversary_prometheus.rs:238` and `metrics.rs:848-849`, and all three are the request-histogram lines. Resolved.

**admission-durations (draft):** not in round 1. The acceptance is observable: one sample per component, the second scrape equals the first, the families test passes and the generated types show no drift.

New findings:
- story:stdin-sigterm-cleanup-steady — warning — the Outcome promises exit 143 "whatever the store is doing: while it opens", but the new test `a_stdin_run_signalled_while_its_store_opens_leaves_no_state` asserts only that the directory is gone. The exit-status assert is listed only for the old test and the after-write test (`:66-68`), yet the "open that fails and exits 1" symptom belongs to the open window. Fix: name the exit status 143 in the new test's bullet. Cited at `.engineering/planning/story/stdin-sigterm-cleanup-steady.md:46`, against `:21-22` and `:66-68`.
- story:feed-wait-under-load — warning — the cited `read == 0` assertion lines `events_range.rs:1046,1056,1071` are not the assertions. Line 1046 is `let head = host`; the `read.load(...) , 0` asserts sit at `:1049-1051`, `:1058-1060` and `:1074-1076`. The unchanged-assertions bullet therefore points at the wrong lines. Cited at `.engineering/planning/story/feed-wait-under-load.md:73-74`.

**What I read:**
- Seven artifact ids, whole bodies, read as files in the tree rather than through `aep plan artifact show`. They are the five wave stories plus the two drafts.
- `acc-r1.md`, the commit body of 52bf1b526, and `.engineering/waves/wave-39.md`.
- In the tree: `processes.rs`, `adversary_processes.rs`, `adversary_processes2.rs`, `adversary_unserved.rs`, `main.rs:1016-1196`, `sqlite.rs:1205-1270`, kernel `postgres.rs:1380-1400`, the kernel `postgres.rs` tests, `.config/nextest.toml`, `metrics.rs` and `observe.rs`.

**What I could not establish:**
- Whether the stdin race goes red on the unchanged `main.rs`; the story itself says it is unreproduced, and the red-first bullet handles that.
- Whether the 10-run and 20-run pool bullets are achievable on this host.
- Whether `record::...` lives in `record.rs`; the file is inferred.
- Whether `story:observe-label-vocabulary` and `story:metric-families-route` are closed. That is dependency state, and I did not check it.

**Out of my lane:**
- `process-tests-hold-their-ports` D3: the structural test over "cases that start processes" only may conflict with the `CASES == every #[test]` pattern it copies, since `processes.rs:206` starts no process. That is design.
- The stdin D2 B pause is production code behind `cfg(debug_assertions)`. That is design and scope.
- `readiness-test-steady-under-load`: the title says "loaded workstation", while D1 closes on one unloaded pool run plus the commit message's own load evidence. I took that as a deliberate decision.

```findings
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 46
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:stdin-sigterm-cleanup-steady — the Outcome promises exit 143 'whatever the store is doing: while it opens', but the new test a_stdin_run_signalled_while_its_store_opens_leaves_no_state asserts only that the directory is gone; the exit-status assert is listed only for the old test and the after-write test (:66-68)"
- file: .engineering/planning/story/feed-wait-under-load.md
  line: 73
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:feed-wait-under-load — the cited read == 0 assertions at events_range.rs:1046,1056,1071 are not the assertions (1046 is 'let head = host'); they sit at :1049-1051, :1058-1060 and :1074-1076, so the unchanged-assertions bullet points at the wrong lines"
```
