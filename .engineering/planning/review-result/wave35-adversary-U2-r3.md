---
format: aep.planning-md/3
id: review-result:wave35-adversary-U2-r3
kind: review-result
status: active
title: Adversary, round 3, on wave 35 U2
relations:
- reviews: story:observe-label-vocabulary
revision: 1
---
```
unit: story:observe-label-vocabulary (U2), findings cover e81576596 (unit head 12e5a206 + this round's test commit)
verdict: CONFIRMED
cases: executed 267→268, red 1
origin: introduced 1 / pre-existing 0 / undecided 0
wrote-outside-worktree: 4 paths (part 6)
needs-coordinator: none
```

Round 3 breaks the rule once more. The exception now names 11 labels, but a console request makes the HTTP families write `route="/api/model"` and `operation="GET /api/model"`. Both are values Spindle defines, and one is a path value. Neither `route` nor `operation` is in the exception.

**1. Diff of the worktree** (`git --no-pager diff --stat a01ed1f1..HEAD` limited to this round's commit):
```
 .../tests/spindle-ingress/adversary_w35_u2.rs      | 111 +++++++++++++++++++++
 1 file changed, 111 insertions(+)
```
Only the test file changed. Committed as e81576596 on `unit/w35-label-vocabulary`; the privacy grep printed nothing.

**2. Case added**, in `<local path>`:
- `every_http_label_value_the_model_does_not_declare_is_under_a_label_the_exception_names`: **red now.**
  - Setup: the same surface fixture `adversary-w27-u7` with the console served, then one `GET /api/model` and a read of `/__spindle/metrics`.
  - Assertion: every non-empty label value of `spindle_http_requests_total` and `spindle_http_request_duration_seconds` passes one of these:
    - a route template or operation the model declares;
    - a `MetricLabelKind`, for `kind`;
    - a value under a label the rule's exception names.
  - New helper in the module: `label_pairs`.
- Output of the case run alone, before the suite:
```
panicked at crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:514:5:
the HTTP families write label values [("route", "/api/model"), ("operation", "GET /api/model")] that the model does not declare, under labels the rule's exception ["carried", "class", "counted", "failure", "method", "mode", "refusal", "retried", "source", "status_class", "timed"] does not name
Summary [0.019s] 1 test run: 0 passed, 1 failed, 243 skipped
```

**3. Suite run**, after the case existed: `SLOT_TIMEOUT=20m cargo nextest run -p spindle-ingress --no-fail-fast` exited 100.
```
FAIL [0.010s] adversary_w35_u2::every_http_label_value_the_model_does_not_declare_is_under_a_label_the_exception_names
Summary [35.864s] 268 tests run: 267 passed, 1 failed, 0 skipped
```
- The suite took 35.9 s.
- The new case is the only red one. The three `ui/dist` cases the brief lists as red on the base passed in this run.
- The "before" count of 267 is this run's 268 minus my one case. It does not come from a separate run.

**4. Finding**
- **What was measured:** `adversary_w35_u2.rs:514`, exit 100. The rule is at `ess/domains/observe.yaml:581-591`, and the same text is in `docs/design/observe.md:293-301` and `CHANGELOG.md:29-35`. The rule says no label value is "a path value or anything else the model does not declare". Its exception lists 11 labels and leaves out `route` and `operation`.
- **What reaches it:** any console request while the run serves the console and observes. In per-command mode, `listener.rs` `noted` (`Asked::Console`) writes the console's path and `"<METHOD> <path>"` into `route` and `operation` (`listener.rs:1377-1384`).
- **Why the code's own list does not help:** `route` and `operation` are in `SPECIFIED_LABELS` ("values come from the specification"), but for the console they don't. My round-2 case trusted that list as its filter, so it missed this.
- **Size:** text only. Cardinality is still bounded because the console has a fixed set of routes.
- **Origin:** introduced. The rule is new in this unit; the base has no `MetricLabel`.
- **Fix:** add `route` and `operation` to the exception for a console request, or write both empty for one.
- **Verdict:** NEEDS-CHANGE, severity warning.

**5. Attacked and not broken**
- The round-3 `name` clause: my round-2 case `every_metric_label_kind_says_what_name_holds_for_it` now passes.
- The 11-label list matches the Spindle-defined labels in the families fixture (round-2 case passes).
- The `MetricLabelKind` description and its `console` variant are consistent.
- The generated outputs match their sources: same `source.schema.json` digest in the Rust and TS outputs and the ESS state.
- No stale copy of the old 4-label exception is left in the repository.

**6. Paths written outside the worktree**
- `<local path>`
- `<local path>`
- `<local path>`
- The harness also wrote background-task output files under `<local path>` (`beur8f1t8.output`, `bdptwl7jd.output`).

**7. Findings**
```findings
- file: ess/domains/observe.yaml
  line: 581
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a console request makes both HTTP families write route="/api/model" and operation="GET /api/model", values Spindle defines and a path value the model does not declare, and the rule's 11-label exception names neither route nor operation (red case adversary_w35_u2.rs:514)
```
