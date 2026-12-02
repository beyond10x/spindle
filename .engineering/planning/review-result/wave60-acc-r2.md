---
format: aep.planning-md/3
id: review-result:wave60-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 60
relations:
- reviews: story:request-span-tree
revision: 1
---
approve

I judged the revised body against the same brief. The two round-1 findings are closed, and the cases added in this round are each observable and tell before from after.

- **404 guard.** `without_traces_the_route_answers_404` is now a plain guard for `GET` and `POST`. It cites the code that already answers 404 (`observe.rs:146-156` and `:1448-1453`), which I confirmed.
- **Family equalities.** `each_span_is_one_sample_of_its_family` is now a table of exact equalities. It drops the store-outside-a-command clause and states which related counts are not equal. `spindle_bindings_total` and its `delivered` label exist in `ess/fixtures/observe/metrics/families.json` and `crates/spindle-telemetry/src/port.rs:305`.
- **Command interval.** The cited `started` to `started.elapsed()` and the `Record::Command` sample are as `host.rs:2793` and `:2831-2833` read.
- **Reset case.** `a_reset_makes_no_store_span` can pass without any sample landing, and the body says so. The in-process `spans::a_store_sample_lands_under_the_open_command` holds the behaviour either way, so this is not a finding.
- **Precision of `at`.** `at` is truncated to whole milliseconds (`frame.rs:374-386`). `start_us / 1000` equalling `at` exactly is therefore checkable.
- **Stale-parent cases.** `a_stale_envelope_opens_no_span_in_a_later_request` and `spans::a_parent_from_another_arming_opens_no_span` each state before and after, and what is observed.
  - The `settle_here` early return exists at `host.rs:3252-3265`, and `staged_envelopes` is the test-only `#[doc(hidden)]` read at `:3278-3283`.
  - The served case's trigger is marked inferred, and the in-process case holds the generation check either way.

Read: `story:request-span-tree`, 1 of 1, the whole revised body plus the diff against the round-0 copy, with the tree checks above. I did not run the `ess` scratch measurements or recompute the KPI figures.

Not established: whether any specification reaches `settle_here`'s early return in one process. The body names a fallback hook for that case.

Out of my lane:
- The Outcome still says "a `command` span per command the request ran" and "a `binding` span per envelope delivered in the process". The new D1 text carves out a stale envelope's work, which gets no span, and the Outcome does not state that exception (scope/design).
- Both new fixtures and the `staged_by` generation design belong to the design critic.

```findings
[]
```
