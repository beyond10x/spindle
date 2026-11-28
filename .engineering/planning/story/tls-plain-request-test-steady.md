---
format: aep.planning-md/3
id: story:tls-plain-request-test-steady
kind: story
status: draft
title: The plain-request-on-TLS test passes when the write meets a closed socket
relations:
- serves: vision:spindle
revision: 1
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

- In this test a write or flush that ends in `BrokenPipe` or `ConnectionReset` counts as the
  connection being closed; the test still fails when the connection stays open past `ANSWER`, ends
  later than `PROMPT`, or answers with `HTTP/`.
- 200 runs of the test alone, under 8 parallel copies, all pass; a mutant listener that answers the
  plain request with `HTTP/1.1 400` still turns it red.
- Each test ends within 60 s; no PostgreSQL-lane test.

## Notes

A backlog draft from a finding in wave 36's local gate. It enters no wave until accepted.
