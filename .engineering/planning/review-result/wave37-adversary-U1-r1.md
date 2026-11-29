---
format: aep.planning-md/3
id: review-result:wave37-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 37 U1
relations:
- reviews: story:tls-plain-request-test-steady
revision: 1
---
unit: story:tls-plain-request-test-steady; head 94a9bffb7, no commit of mine
verdict: nothing found (no red case); 2 judgement notes
cases: executed 248→248 (before: the implementor's report "246 -> 248 passed"; nothing committed), red 0
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: <local path>
needs-coordinator: none

1. git --no-pager diff --stat: empty. Probes were written into adversary_w31_u3.rs, run, saved to
   probes.patch in scratch and removed with `git apply -R` (only my own additions). No product file touched.

2. Probes (uncommitted, all green = the plain-request check detects the stand-in):
   Stand-in listeners (std TcpListener in a thread) run against a verbatim copy of the test body
   (`plain_verdict`), the three assertions returned as Err:
   - Hang (holds the socket ANSWER+2 s): "not ended: Err(WouldBlock) Written". Detected, ~10 s.
   - LateClose (reads head, closes after PROMPT+1 s): "late: 4.008 s Written". Detected.
   - AnswerUnread (peek, write HTTP/1.1 400, drop with unread data -> RST), 50x: every run
     "answered: HTTP/1.1 400 ... Written". Linux keeps queued data readable before ECONNRESET and
     read_to_end keeps the bytes it read, so the RST does not hide the answer. Detected 50/50.
   - AnswerUnreadAbort (same, SO_LINGER 0), 50x: detected 50/50.
   - reset_connection, 8 threads x 100, send_until_closed and a plain write_all:
     {"Closed(BrokenPipe)": 800, "Err(BrokenPipe)": 800}. Deterministic under 8-way parallelism.
   - Against the real TLS listener, 200 plain connections each:
     unit write (one write_all):  "Written / Ok(7)": 200
     base write (piecewise write!): "Err(ConnectionReset) / Ok(7)": 10, "Ok / Err(ConnectionReset)": 129, "Ok / Ok(7)": 61
     (Ok(7) = the 7-byte TLS alert rustls writes; not "HTTP/", accepted by the test as intended.)
   Command: cargo test -p spindle-ingress --test spindle-ingress -- probe_w37 (through the slot shim);
   logs probe1.log, probe2.log. Longest probe 10.06 s (Hang), not committed.

3. Suite run: none. No case was added, so no suite run measures a finding.

4. Judgement findings (tree 94a9bffb7):
   J1 adversary_w31_u3.rs:383-385, note, CONFIRMED, introduced. The doc comment says the listener
      may close before the request is all written. With `request()` written in one write_all the
      write met the closed socket 0/200 times, against 10/200 with the base's piecewise `write!`.
      The steadiness comes from the one-call write; the Closed branch of send_until_closed is not
      reached by this test and is covered only by the two reset_connection cases. Reaches: nothing
      wrong at run time; the comment and the commit message misattribute the fix. Fix: say so in
      the comment.
   J2 adversary_w31_u3.rs:211-214, note, CONFIRMED, introduced. `send` changed for its three TLS
      callers (https :312, idle :504, close :538): the base `write!` on a rustls StreamOwned
      emitted one TLS record per format piece (about 10); now one record per request. Coverage of a
      head split across records is gone from this file. No mutant shown: the head parsing is
      hyper's, nothing in this crate reads it by record.

5. Attacked, not broken: hang until ANSWER, close past PROMPT, HTTP 400 then RST without reading
   (both close kinds), another error kind swallowed (only BrokenPipe | ConnectionReset match;
   Interrupted is retried by write_all; anything else panics), determinism of the reset cases
   under 8 threads, behaviour of `send` on a reset connection (still panics, BrokenPipe).

6. Outside the worktree: the four scratch paths in the header.

```findings
- file: crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs
  line: 383
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the plain request is now one write_all and never meets the closed socket (0/200 vs 10/200 piecewise), so the comment crediting send_until_closed for the steadiness misattributes the fix
- file: crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs
  line: 211
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: send now writes each request as one TLS record instead of one per format piece, so the three TLS callers no longer send a head split across records
```
