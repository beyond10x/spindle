---
format: aep.planning-md/3
id: review-result:wave50-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 50 U3
relations:
- reviews: story:kpi-runtime-figures
revision: 1
---
U3 adversary round 1 (kpi-runtime-figures), cases at f1548864c on adv/w50-u3: NEEDS-CHANGE, 1 red

unit: story:kpi-runtime-figures at a0f116754 (base 5a7e689e5); cases at f1548864c on adv/w50-u3
verdict: NEEDS-CHANGE
cases: executed 314→316, red 1
origin: introduced 1 / pre-existing 0 / undecided 1
wrote-outside-worktree: 5 paths (below)
needs-coordinator: whether a per-command store-call figure is added here (a figure beyond the 13: D11 departure, catalogue regeneration) or drafted as a follow-up

1. git diff --stat a0f116754..f1548864c (test files only)
 crates/spindle-host/tests/spindle-host/figures.rs                  |   2 +  (one line: mod adversary_w50_u3;)
 crates/spindle-host/tests/spindle-host/figures/adversary_w50_u3.rs | 249 +

2. Cases (run alone first: cargo nextest run -p spindle-host --test spindle-host -E 'test(adv_w50_u3)', exit 100)
- adv_w50_u3_one_more_log_read_per_command_moves_a_runtime_figure: RED. Rally through the story's own Counting on supplied memory stores. Run 1 passes every call through. Run 2 reads events_head once more after each write. Asserts that some figure moves.
  panicked at .../figures/adversary_w50_u3.rs:220:5: 87 more reads of the event head, one per write of 87 commands (...), moved none of rally's runtime figures
  left:  Figures { commands: 87, store_rows: 87, store_bytes: 21752, host_turns: 21, envelopes: 66, envelope_bytes: 18573, allocations: 109581 }
  right: (identical)
- adv_w50_u3_rally_on_the_laptop_stores_counts_as_on_memory_but_allocations: GREEN. With allocations set aside, rally on laptop.toml (SQLite) gives the same 6 figures as on memory. The departure's claim holds for those figures.

3. Suite: env -u NEXTEST_TEST_THREADS cargo nextest run --locked -p spindle-host --test spindle-host --no-fail-fast
   316 tests run: 315 passed, 1 failed (the red case), 15 skipped; 12.1 s; exit 100. figures_are_the_same_on_two_runs 0.157 s. Before = 314 (nextest list with adv_w50_u3 deselected).

4. Findings
- F1 warning NEEDS-CHANGE introduced: crates/spindle-host/tests/spindle-host/figures/adversary_w50_u3.rs:220 (case above).
  What was measured: 87 extra store reads leave all 13 figures unchanged.
  What reaches it: no figure counts a store read. The memory departure removes the one place the cost shows. On memory, events_head is a lock with no allocation. On SQLite it is feed_end/feed_last (crates/spindle-kernel/src/sqlite.rs:1966-2010), a galloping search where each probe is a blocking log call. CountingStore passes it through uncounted (crates/spindle-telemetry/src/kernel.rs:211). The host already calls it at host.rs:1787. This is the regression class in the story's Why ("48 blocking log reads"). runtime.bulk_write.log_calls holds only commit_all of the kernel unit test. The Outcome promised "memory and SQLite stores"; the departure keeps neither the SQLite workload nor any measure of its cost.
  Fix to name: one deterministic figure of store calls per workload, for example calls through CountingStore including events_head, or blocking log calls counted on the calling thread before block_on (as LOG_CALLS is, sqlite.rs:294-302) on rally over laptop.toml. That figure is backend-stable, where the allocations are not.
- F2 note CONFIRMED undecided: crates/spindle-host/tests/spindle-host/figures.rs:165-169. `envelopes` reads only binding.<b>.sent. A Redelivered send (endpoint.rs:395-397) goes onto the channel, but neither envelopes nor the rebuilt envelope_bytes counts it, so a regression that resends is invisible. No case: the in-process host offers no way to force a redelivery from a test. The rebuild itself matches the sender: the same Envelope type, per-sender ids from 1, sent_at_us from the same manual clock, fields = invoked.input. So D4's computed bytes hold for first sends.

5. Attacked, not broken
- Cross-machine and ordering: the baseline was matched in 24 separate processes (nextest --stress-count 12, twice). The second run had CI/GITHUB_ACTIONS/TZ/LANG/LC_ALL/RUST_BACKTRACE/RUST_LIB_BACKTRACE set (not checked whether these reached the build node). It was also matched under cargo test (libtest, threads, beside figures_are_the_same_on_two_runs). This was a probe and was not committed.
- Feature unification: these builds used -p spindle-host and still matched the baseline. A diff of cargo tree features between -p and --workspace shows only hashbrown inline-more, smallvec const_generics and similar, nothing that changes allocation counts.
- Lazy and global state in the window (ess-primitives OnceLock/interning, thread-local caches): any first-touch work would break first==second, and it doesn't.
- Path length, clock, histograms: memory stores do not touch the state directory; histograms are fixed-bucket atomics.
- spindle-kpi check: every runtime figure is exact with tolerance absolute 0 and lower-is-better. Worse fails and better fails until taken. The postgres lane's -E filter excludes figures, so it does not overwrite measurements.
- Budget: figures test 0.157 s; the whole spindle-host binary takes 12.1 s across 316 tests.
- Side effect: the 2 added tests change the test.workspace.tests count in kpi/baseline/test.json if that figure is held.

6. Paths written outside the worktree
<local path> this file. No base or mutant copies were made. The temporary probe test was removed before commit.

```findings
- file: crates/spindle-host/tests/spindle-host/figures/adversary_w50_u3.rs
  line: 220
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: no runtime figure counts a store read, so with rally on memory stores one more blocking SQLite log read per command (events_head, uncounted by CountingStore) moves none of the 13 figures
- file: crates/spindle-host/tests/spindle-host/figures.rs
  line: 165
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: undecided
  message: envelopes and envelope_bytes count first sends only (binding.<b>.sent), so redelivered envelopes put on the channel are not counted
```
