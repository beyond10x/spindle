---
format: aep.planning-md/3
id: review-result:wave61-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 61 U1
relations:
- reviews: story:otlp-trace-export
revision: 1
---
unit: wave 61 U1, story:otlp-trace-export, implementation at 501ceeb61; cases committed as 665bbe36a on adv/w61-otlp
verdict: NEEDS-CHANGE
cases: executed 2969→2974, red 2
origin: introduced 5 / pre-existing 0 / undecided 0
wrote-outside-worktree: 9 paths
needs-coordinator: none

1. `git diff --stat 501ceeb61 HEAD` (all test files plus the KPI baseline the brief requires; no implementation path)

```
 .../tests/spindle-cli/adversary_w61_u1.rs          | 659 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 kpi/baseline/test.json                             |   2 +-
 3 files changed, 661 insertions(+), 1 deletion(-)
```

Commit: 665bbe36a. Two mutants were applied to crates/spindle-cli/src/otlp.rs for a while, one at a time, and each was restored from a copy. The worktree is clean.

2. Cases in crates/spindle-cli/tests/spindle-cli/adversary_w61_u1.rs. Each is one served run with its own receiver held on 127.0.0.1, and one 20 s deadline. Summed time 4.8 s, and every case is under 2 s.

| case | against 501ceeb61 | time | what it shows |
|---|---|---|---|
| a_lowercase_post_reaches_the_collector_as_post | RED | 0.056 s | `[http.otlp] method = "post"` passes `check_observe` (eq_ignore_ascii_case). The collector then gets `post /v1/traces`, but HTTP methods are case-sensitive |
| a_certificate_failure_line_names_no_host | RED | 0.061 s | https://localhost:<port> with a cert valid only for 127.0.0.1: the "trace export failing" line names the host and the certificate's address |
| the_pause_doubles_and_a_success_resets_it | green | 1.87 s | Failing posts are 100, 200 and 400 ms apart. After a 200, the next failing posts are under 1 s apart, not 1.6 s. The secret is in no stderr line, scrape or body. sent+failed+dropped equals the traces recorded, and every posted trace is counted exactly once |
| a_burst_is_sent_once_in_batches_of_at_most_64 | green | 1.26 s | 150 traces sent to a receiver that answers slowly: every batch holds 64 or fewer, each trace is sent once, sent = 150, nothing failed or dropped, and batches do form |
| a_signal_ends_a_run_whose_post_is_stalled | green (guard) | 1.55 s | SIGTERM during a post that never gets an answer (timeout_ms 1500): the run exits 143 within 4.5 s |

Red output from the first run of the cases alone (before the suite):

```
thread 'adversary_w61_u1::a_certificate_failure_line_names_no_host' (710961) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w61_u1.rs:464:9:
the failing line names a host: b10x-spindle: trace export failing: the HTTP call `otlp` failed: TLS: invalid peer certificate: certificate not valid for name "localhost"; certificate is only valid for IpAddress(127.0.0.1); the traces of each post that fails are dropped, and the next post waits a pause that doubles up to 5000 ms

thread 'adversary_w61_u1::a_lowercase_post_reaches_the_collector_as_post' (710960) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w61_u1.rs:359:5:
the request line a collector reads: "post /v1/traces HTTP/1.1"
```

In that first run the signal case also failed, because it asserted a successful exit. A SIGTERM exit is 143 by design (egress.rs:479), so the error was in my case, not the product. I fixed it to expect 143 before the suite ran, and it is green since.

Mutants. Each was applied in the worktree, the tests were run, and the file was restored. Diffs: scratch mutant-A.diff and mutant-B.diff.
- A: `pause = pause.min(cap)` (the pause never doubles) plus `BATCH = 65`. All 8 `otlp_export::*` cases PASS. `the_pause_doubles…` fails ("gaps [100.99ms, 101.25ms, 101.30ms]") and `a_burst…` fails ("a batch of 65 traces").
- B: the success branch no longer resets the pause. All 8 `otlp_export::*` cases PASS. `the_pause_doubles…` fails ("the next failing posts are 1.606989381s apart").

3. Suite: `slot --timeout 30m task check:the_tests_pass_within_the_budget` (after the cases existed). Exit 201.

```
     Summary [  67.125s] 2974 tests run: 2969 passed, 5 failed, 265 skipped
        FAIL [   0.055s] ( 483/2974) spindle-cli::spindle-cli adversary_w61_u1::a_certificate_failure_line_names_no_host
        FAIL [   0.049s] ( 484/2974) spindle-cli::spindle-cli adversary_w61_u1::a_lowercase_post_reaches_the_collector_as_post
        FAIL [   0.006s] ( 645/2974) spindle-cli::spindle-cli deploy::the_ui_is_served_from_the_binary
        FAIL [   0.021s] ( 784/2974) spindle-cli::spindle-cli observe_panel::the_panel_is_one_self_contained_page
        FAIL [   0.020s] ( 787/2974) spindle-cli::spindle-cli observe_panel::the_panel_may_be_framed
within: 69.406 s of 120 s, the command failed with status 100
```

- The three non-adversary failures come from this tree, not the change: ui/ is not built here, and the build says "ui/dist-panel/panel.html is missing … build ui/ first". `task check` builds ui first.
- Before: 2969, the implementor's baseline. After: 2974. Taken in with `slot task kpi:take LANES=test`: "test.workspace.tests 2974, better than 2969".
- clippy `-p spindle-cli --all-targets -D warnings` and rustfmt are clean.

4. Findings. All of them cover 501ceeb61.

- crates/spindle-cli/src/otlp.rs:181 (`unaddressed`), NEEDS-CHANGE, introduced, warning.
  - What was measured: adversary_w61_u1.rs:464 is red. The line names `"localhost"` and `IpAddress(127.0.0.1)`. `unaddressed` strips only "connecting to <addr>: " and "TLS with <addr>: ". The rustls error after them still holds the expected server name and the names the certificate presents.
  - What reaches it: any `https://` collector whose certificate does not name the URL's host, such as a wrong `ca_file`, a rotated cert or an alias host.
  - D6 says the call is named "never [by] the URL", and the departure the implementor reported claims the address is removed.
  - Fix: either name the TLS failure without rustls' detail (for example "TLS: the certificate does not name the call's host"), or say in D6 that a certificate error carries names.
- crates/spindle-capability/src/environment.rs:443 (`check_observe`), NEEDS-CHANGE, introduced, warning.
  - What was measured: adversary_w61_u1.rs:359 is red. The receiver read `post /v1/traces HTTP/1.1`.
  - What reaches it: an operator who writes `method = "post"`. The document accepts it, and `Call::new` (calls.rs:208) sends the bytes as written.
  - `[egress]`'s check at :425 has the same shape and was already there at 82b8d0afd. That one is pre-existing and is not raised separately.
  - Fix: compare case-sensitively ("method must be POST"), or have `Call::new` send the uppercase method.
- crates/spindle-ingress/src/observe.rs:1067, CONFIRMED, introduced, note.
  - What was read: `Arc::new(trace)` runs on every traced request, whether or not the run exports. A traced run without `[observe]` now makes one more heap allocation per request on the listener thread.
  - Measured and derived says "Untraced runs and traced runs without [observe]: none".
  - No case was written: allocations can only be counted with a global allocator in the spindle-ingress binary, and `Recorder::record` is pub(crate). Untraced runs and the runtime KPI lane are not affected (no recorder).
- crates/spindle-cli/tests/spindle-cli/otlp_export.rs:674, CONFIRMED, introduced, note.
  - `an_unreachable_receiver_drops_and_counts` binds a port, drops it, and then points the run at it. On a shared host another process can take the port between the two steps, and then the case fails ("failed 1" never comes, or "sent" appears).
  - The story's acceptance prescribed this method ("bound, then closed").
- crates/spindle-cli/src/otlp.rs:283, CONFIRMED, introduced, note.
  - The unit's own suite let three mutants through: no doubling (:301), no reset on success (:283), BATCH 65 (:40). The suite never times a pause and never sends more than 6 traces.
  - The adversary cases now kill all three. No implementation change is needed.

5. Attacked and not broken:
- Ids are passed through unchanged as lowercase hex, 32 and 16 characters (uuid simple and `{:016x}`, base ≥ 1).
- Times are decimal strings in nanoseconds. kind and status are integers. `intValue` is a string. A span with no parent has no `parentSpanId`.
- No post is empty: `batch` never returns an empty vector to a post.
- There is one resource per component, and the system name is used where a span has no component.
- No trace is exported twice, and counts add up with a 200 receiver and with a 503 receiver (the green cases).
- The listener never waits on the receiver: `try_send` (the unit's stalled case, with code read).
- The queue is bounded by the ring.
- On a disconnected queue the exporter sleeps instead of spinning.
- A run halted during a pause leaves within 20 ms per step.
- A SIGTERM during a stalled post exits within timeout_ms.
- The secret is in no line, metric or body.
- A timeout line and a connect line name no address.
- `--component`, `--front`, `--stdin` and `--scenario` never reach the export or the D2 line (they take branches before serve).
- No recorder clone is taken before `exporting_traces` (serve.rs:593 is after :546).
- A malformed answer cannot cause a panic: only the status is read, and mapping uses `unwrap_or_default` throughout.

6. Paths written outside the worktree, all under <local path>
- run1.log
- run2.log
- suite.log
- mutant-A.log
- mutant-B.log
- mutant-A.diff
- mutant-B.diff
- otlp.rs.orig
- commit-msg.txt
- U1-r1.md (this report)

The build output went to the worktree's own target/ through the pool.

7. Findings block

```findings
[
  {"file": "crates/spindle-cli/src/otlp.rs", "line": 181, "category": "acceptance", "severity": "warning", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "A TLS failure line still names the call's host and the certificate's names, because unaddressed strips only the address prefix and not rustls' NotValidForName detail (red: adversary_w61_u1::a_certificate_failure_line_names_no_host)."},
  {"file": "crates/spindle-capability/src/environment.rs", "line": 443, "category": "boundary", "severity": "warning", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "check_observe accepts method \"post\" in any case, and Call::new sends it as written, so a collector reads the unknown method `post` (red: adversary_w61_u1::a_lowercase_post_reaches_the_collector_as_post)."},
  {"file": "crates/spindle-ingress/src/observe.rs", "line": 1067, "category": "judgement", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "Every traced request now makes one more heap allocation (Arc::new) on the listener thread even without [observe], against the story's claim of no cost for traced runs without export."},
  {"file": "crates/spindle-cli/tests/spindle-cli/otlp_export.rs", "line": 674, "category": "judgement", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "an_unreachable_receiver_drops_and_counts binds, drops and reuses a port, so another process on the shared host can take it and make the case flaky."},
  {"file": "crates/spindle-cli/src/otlp.rs", "line": 283, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "The unit's suite stays green with no pause doubling, no reset on success, or a batch of 65; the adversary cases now kill all three."}
]
```
