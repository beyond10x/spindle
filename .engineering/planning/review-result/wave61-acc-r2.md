---
format: aep.planning-md/3
id: review-result:wave61-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 61
relations:
- reviews: story:otlp-trace-export
revision: 1
---
approve

I re-read the revised body at `<local path>` against the `.r0` copy and checked the changed claims in the wave-60 tree. All three round-0 findings are resolved:

- **`sent` count:** `an_open_match_reaches_the_receiver` now reads `sent 1` with no `failed` or `dropped` series.
- **Non-2xx, timeout and recovery:** two new cases cover them.
  - `a_failing_receiver_counts_and_recovers` takes a 503, then a 200, and checks `failed 1`, `sent 1`, the status in the stderr line and the recovery line. The 503 wording matches `calls.rs:406`, which prints "answered {status}" with the call's name.
  - `a_receiver_past_its_timeout_counts_failed` runs with `timeout_ms = 500`.
  - The stalled case now uses `timeout_ms = 2000` and checks the scrape inside that window. The end-wait contradiction is closed because a case ends by killing the child (`observe.rs:76-81`).
- **OTLP envelope:** it is now pinned by a committed example compared byte for byte, plus assertions on named fields.
  - D3 names the fields and says keys are written sorted. That holds: the `serde_json` entry in `Cargo.lock` has no `indexmap`.
  - The recording switch `SPINDLE_RECORD` is the repository's own (`console_pages.rs:11-13`).
  - `Webhook::answer_with` exists (`egress.rs:78`).

Read: 1 artifact (`story:otlp-trace-export`, revised body plus the diff against `.r0`). I did not run `aep plan artifact show`, because the brief supplies the body as a file.

Could not establish:
- Whether the "no `failed` series before 400 ms" check in the timeout case holds under pool load. That is a test-stability point, not a missing check, so it does not set the verdict.
- Whether a real collector accepts the body. The story states this as Medium confidence, and the pinned example narrows it.

```findings
[]
```
