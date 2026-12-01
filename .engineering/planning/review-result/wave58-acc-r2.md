---
format: aep.planning-md/3
id: review-result:wave58-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 58
relations:
- reviews: story:deployed-queue-gauges
revision: 1
---
approve

The round 2 body fixes my round 1 finding. Bindings that may be reported are now derived by one named function, `spindle_ingress::reportable_queues`. `Control::start` calls it, and the ingress cases call it too (draft:120-125). The new case `reportable_queues_names_what_each_component_may_report` (draft:238-244) checks what it returns. `a_frame_reading_is_written_as_a_served_run_writes_its_queues` (draft:246-257) now expects the exact `spindle_binding_unacknowledged_envelopes` and `spindle_timer_pending_ticks` lines. It also states that the case fails if that function returns nothing.

What I read: the one artifact, `story:deployed-queue-gauges`, from the scratch draft, plus a `diff` of round 1 against round 2. At 51048d146 I checked each new citation, and all hold:
- `notice()` in `metrics.rs:1870`
- the rally load in `metrics.rs:1974`
- `pin-post` is `at_least_once` from `notice-source` to `notice.sink.Pin` (`notice/components.yaml:27`)
- rally's periodic binding `tick` (`examples/rally/ess/components.yaml:49`) runs `rally.table.Tick`, which `rally-table` accepts
- rally's event bindings are `at_most_once` at `:72-122`
- the other caller of `deployment_exposition`, at `metrics.rs:1824`
- the re-export at `lib.rs:103`

What I could not establish:
- No control-level case shows a binding gauge line, because `notes` has no `at_least_once` or periodic binding. The hub passing the result of `reportable_queues` through to `deployment_exposition` is therefore covered by the shared function signature, not by a scrape. I see no way to fix that within this story, so it is not a finding.
- I still did not check that `shelf-0`'s own host reading stays at zero, or the sizing figures of D5.

```findings
[]
```
