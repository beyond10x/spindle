---
format: aep.planning-md/3
id: story:tls-plain-request-test-steady
kind: story
status: implemented
title: The plain-request-on-TLS test passes when the write meets a closed socket
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs
revision: 9
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T23:53:28Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-11-28T23:53:29Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-11-29T00:48:27Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
## Outcome

`spindle-ingress adversary_w31_u3::a_plain_request_on_the_tls_port_is_closed_at_once` gives the same
verdict on every run: a listener that closes a plain-HTTP connection before the client has written
its whole request passes the test, as the closing the test asks for.

## Why

On 2026-11-29 the local gate of wave 36 failed once on this test, in 0.015 s:
`adversary_w31_u3.rs:221: the request is written: Os { code: 32, kind: BrokenPipe }`. The same
failure was seen during wave 35. The helper `send` (`adversary_w31_u3.rs:204-223`) expects its write
to succeed; when the TLS listener closes the plain connection at once, which the test checks for,
the write can meet the closed socket first and the test panics before its assertions run.

## Acceptance

- A new case writes a plain request with the test's write path to a loopback listener that accepts
  the connection and resets it (`SO_LINGER` 0) before the client writes, after the client has read
  the reset: run against the unchanged `send` it panics with `BrokenPipe` or `ConnectionReset` on 20
  of 20 runs, and against the changed write path it counts the connection as closed on 20 of 20
  runs.
- `a_plain_request_on_the_tls_port_is_closed_at_once`, with its request unchanged in size, passes
  200 of 200 runs under 8 parallel copies.
- With the TLS listener replaced in scratch (not committed) by one that reads a plain request
  through its blank line, then answers it with `HTTP/1.1 400` before closing,
  `a_plain_request_on_the_tls_port_is_closed_at_once` fails on 20 of 20 runs.
- No test is added to the PostgreSQL lane.

## Notes

A backlog draft from a finding in wave 36's local gate. It enters no wave until accepted.

## Scope

Derived 2026-11-29 by the coordinator at af30c3db. Every line is **cited** (read from the tree).

- **Primary surface:** `crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs` — cited
- **Symbols:** `send` (`adversary_w31_u3.rs:204-223`, `write!` then `.expect("the request is
  written")` at :221, `flush().expect(..)` at :222); `a_plain_request_on_the_tls_port_is_closed_at_once`
  (:282-304: connect, `send`, `read_to_end`, three assertions on `ANSWER`, `PROMPT` and `HTTP/`) — cited
- **Other callers of `send`:** the other tests of the file use it on TLS or answered connections;
  the change stays inside the one test (a local write that maps `BrokenPipe` and
  `ConnectionReset` to "closed"), so `send` keeps failing loudly for them — cited
- **Product code:** none; the listener's closing is the behaviour under test — cited
- **Would collide with:** any change to `adversary_w31_u3.rs`; no other story of the wave

## Delivered

Wave 37, unit U1, merged into wave/37 at 78eac55c (unit 94a9bffb, round 2 1e473b5e); adversary round 1 found no red case and two notes, both fixed in round 2.

Changed from the plan, during the wave:

- The test now writes its plain request in one write; by the adversary's count that write met the closed socket 0 of 200 times, where the old piecewise write did 10 of 200. Counting `BrokenPipe` and `ConnectionReset` on that write as closed is the guard if it still does; only the reset cases reach that branch.
- `send` keeps its piecewise write and its panics for its other three callers; a new case, `send_still_fails_on_a_reset_connection`, holds that.
