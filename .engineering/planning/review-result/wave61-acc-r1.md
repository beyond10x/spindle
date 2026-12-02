---
format: aep.planning-md/3
id: review-result:wave61-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 61
relations:
- reviews: story:otlp-trace-export
revision: 1
---
needs-revision

- story:otlp-trace-export — the acceptance never reads `spindle_trace_exports_total{exported="sent"}`, so the Outcome's "every exported ... trace is counted" is observed for `failed` and `dropped` only; a run that exports and never counts `sent` passes every case — .engineering/planning/story/otlp-trace-export.md:294
- story:otlp-trace-export — the Outcome's "any status but `2xx`" and "a timeout" drop-and-count, and the stderr line "when they succeed again", have no case: the receiver answers `200` or never, and the stalled case "ends without waiting for the timeout", so only no-connection is shown to count `failed` — .engineering/planning/story/otlp-trace-export.md:308
- story:otlp-trace-export — the received body is checked only by the test's own reading of D3 against the trace route, so nothing fixes the OTLP envelope (`resourceSpans`/`scopeSpans`/`spans`, `attributes` as `key`/`value.stringValue`, `status.code`) that a collector reads, and the Confidence section concedes no collector is run — .engineering/planning/story/otlp-trace-export.md:283

Fixes. For the first, add a `sent` scrape to a served case that gets a 200, for example `an_open_match_reaches_the_receiver`. For the second, add a case where the receiver answers 503 and checks `failed` and the recovery line, plus a timeout case that checks `failed` after `timeout_ms`. For the third, name the exact envelope field names in `otlp::tests::the_fixture_maps_span_by_span`, or compare against a committed OTLP/JSON example.

What I read: 1 artifact, `story:otlp-trace-export`. I read the body at the scratch path in full, plus the critic procedure and rubric. In the wave-60 tree I confirmed these against the fixture, the baselines and the test files:
- The fixture `ess/fixtures/observe/traces/rally-open-match.json` matches the mapping cases: 9 spans, components, S2's start time, and every result `ok`.
- The cited anchors exist: `mod request_spans;` at `main.rs:129`, `egress::Webhook` and `egress::environment`, `Surface::tracing` at `surface.rs:1847`, `HttpUnused`, and `recording_never_blocks_a_command`.
- The KPI baselines hold: `build.lock.packages` 336, `build.lock.duplicates` 14, `test.workspace.step_ms` 65,200 and `slowest_ms` 13,094.
- The `request_spans` cases show rally's `OpenMatch` trace carries the binding spans.

I did not run `aep plan artifact show`, `kinds` or `lifecycle`, because the brief gave the body as a file and the draft in the store is older.

What I could not establish:
- Whether a served `OpenMatch` always yields exactly one trace, so that "exactly one `POST /v1/traces`" holds. I did not run anything.
- The `task check:kpi` figure for `test.workspace.tests` (2,950). I did not find that value in the baseline.
- Out of my lane, and not part of this verdict: the stalled case sets `timeout_ms = 3000` while the end order waits up to `timeout_ms` for the post under way (D5 End). That is a design and consistency point, not an acceptance one.

```findings
- file: .engineering/planning/story/otlp-trace-export.md
  line: 294
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "no served case reads spindle_trace_exports_total{exported=\"sent\"}, so the Outcome's 'every exported ... trace is counted' is observed for failed and dropped only"
- file: .engineering/planning/story/otlp-trace-export.md
  line: 308
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the Outcome's non-2xx and timeout drops (counted failed) and the stderr line when exports succeed again have no case: the receiver answers 200 or never, and the stalled case ends before timeout_ms"
- file: .engineering/planning/story/otlp-trace-export.md
  line: 283
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the received body is checked only against the test's own reading of D3 and the trace route, so nothing fixes the OTLP/JSON envelope field names a collector reads; no golden body or named envelope fields in the mapping test"
```
