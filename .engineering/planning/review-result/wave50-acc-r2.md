---
format: aep.planning-md/3
id: review-result:wave50-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
needs-revision

Seven of the eight round-1 findings are resolved. One is only partly resolved, and I found one new gap. Both are on U1.

Round-1 findings, one by one:

1. `the_state_flag_wins_over_the_variable`: resolved. It is now marked "Passes before as well" and says it pins D4's precedence, with the first case as the one that fails before (s1-acceptance.md:44-47).
2. `--scenario` and `--component` beside `--stdin`: resolved. `the_variables_with_stdin_scenario_or_component_exit_2` covers six runs, each exit 2 naming the variable and the flag, with nothing listening (s1-acceptance.md:37-41).
3. Timeout, name limit and half-set single form: resolved.
   - `the_single_form_half_set_exits_2` covers both halves (s1-acceptance.md:34-36).
   - The unit tests cover the 2000 ms default, a set 1500, a listed consumer's `_TIMEOUT_MS` reaching its planned call, and the 63/64-character limit (s1-acceptance.md:63-71).
4. The "well within 60 s" bound: resolved. It is replaced by a measured time per case and every case over 5 s named. Nextest kills a case at 60 s (`.config/nextest.toml`: `slow-timeout` period 30 s, `terminate-after` 2). The step stays under 120 s, with before and after times reported (s1-acceptance.md:7-12).
5. D6 docs and status row: **partly resolved**. See finding 1 below.
6. IndexedDB: resolved. The outcome now says no case covers it and the claim rests on D1 A, which changes no store (s3-outcome.md:7-12).
7. D3 retry: resolved.
   - The retry claim is gone. D3 says nothing retries and the caller receives the store's `Conflict` (s3-decisions.md:29-36).
   - The new kernel-level case `a_re_key_racing_a_creation_is_refused_whole` fails before, because only `t1` is written and no conflict arises (s3-acceptance.md:35-40).
   - The kernel wraps the store error as `Store(#[from] StoreError)` (lib.rs:256), so the case is checkable. The test stores that implement `Store` already exist in the kernel's tests.
8. SQLite run of the carried `adversary_re_key` case: resolved. The unit gives it a second run on a SQLite scratch file (s3-acceptance.md:10-14).

New findings, from re-reading the round-2 text:

- **D6 `[egress]` page.** D6 says the `[egress]` page of the docs states that a consumer from the variables posts as a document entry does (s1-decisions.md:62-63). The acceptance docs line lists the status row, `deployment-targets.md`, the three generated pages and `docs-check` (s1-acceptance.md:74-80). It does not name that page. The scope's docs entry does not name it either (s1-scope.md:23-26). The page is in the tree at `website/docs/concepts/environment-and-admission.md:167`. That half of D6 can be dropped with nothing failing, which is the round-1 finding on that line.
- **D7 environment unsets.** D7 adds five `env -u` names to three Taskfile lines and to the pinned macOS line in `scripts/gate-scripts.adversary-test.sh:275` (s1-decisions.md:64-68). No line of s1-acceptance.md (1-80) checks it. Only that pin could fail, and it follows the edit. Dropping the five names from the Taskfile and the pin together fails nothing.

Out of lane:
- U2's merge order and the shared `CHANGELOG.md`/`status.rs` text.
- The D3 retry design.
- Whether the single form and the consumer-list form should be refused together.
None of these set this verdict.

Read: both ids' plan files in full (s1 and s3, five files each), plus brief-r2, ind-acc-r1, `wave-50.md` and `approval.md`. In the tree at 49631a56b I read the nextest config, the Taskfile lines, `status.rs:500-510`, the gate-scripts pin, `execute.rs:2020-2050`, `store.rs:385-420` and the store-error wrapper in `lib.rs`.

Not established:
- I ran no case or gate. "Fails before" and "passes before", the 60.0 s and 54.2 s timings, and the postgres lane's 100 s bound are unchecked.
- I did not check that the ESS 0.99.2 line references are exact.
- The store drafts of both stories are still at revision 1 and carry the old text. The s1 draft still says "An event named both … exits 2", which D5 reverses (store line 33). The s3 draft still offers "or … refused as unsupported" (store line 13). The plan files must be written into the store before a reviewer judges the store. I judged the plan files, as the brief says.

```findings
[
  {"file": "w50/plan/s1-decisions.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: D6 promises that the [egress] docs page states a consumer from the variables posts as a document entry does; the acceptance docs line and the scope name neither that page nor a check, so the claim can be dropped with nothing failing (w50/plan/s1-decisions.md:62-63 vs w50/plan/s1-acceptance.md:74-80)"},
  {"file": "w50/plan/s1-decisions.md", "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "message": "story:run-reads-cloudspec-events-environment: D7 (five CLOUDSPEC_ESS_* names unset in the test step, the PostgreSQL lane and the macOS lane, and the pinned line at gate-scripts.adversary-test.sh:275) has no acceptance line; dropping the unsets from the Taskfile and the pin together fails nothing (w50/plan/s1-decisions.md:64-68)"}
]
```
