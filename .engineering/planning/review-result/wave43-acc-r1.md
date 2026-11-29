---
format: aep.planning-md/3
id: review-result:wave43-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 43
relations:
- reviews: story:control-process-metrics
revision: 1
---
Verdict: needs-revision (3 warnings, no blocker). Read at e92cf1e8c.

1. The acceptance called `task check:the_observe_domain_validates` the `--check` regeneration of
   the observe projections; that task checks only `ui/src/api/generated`, so a stale
   `ess/generated/jsonschema` or `crates/spindle-observe-api` would pass it (Taskfile.yml:334-345).
   Fixed: the acceptance names `task check:the_generated_types_have_no_drift` beside it.
2. `metrics::tests::a_frame_is_written_as_its_counters_are` did not say whether the served run's
   path is `counted` or the whole exposition; the whole exposition always writes
   `spindle_resets_total` and `spindle_metrics_series_mode`, which the frame form must not (D8).
   Fixed: the test compares the lines of `counted` only.
3. D9 changes the `MetricFamilies` summary, and no acceptance line checked it. Fixed: the
   specification line checks the summary.

Confirmed against the tree: the unknown route answers 404; `counted` maps to 15 families; frame
counters are named `command.<c>.<o>`; `History::samples` filters by the clock when read; labels
are `List<String>`; `WINDOW` and `Clock` are public.
