---
format: aep.planning-md/3
id: review-result:wave57-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
approve

Round 3 fixes my round 2 finding. In `the_observe_listener_routes_no_operation` (.engineering/planning/story/component-process-observe.md:348-356), the case now sends a `POST` to the derived routes of `notes.shelf.ShelveNote` and `notes.pad.WriteNote`, with each path taken from the `route` helper (`run_component.rs:243-265`). Both must answer `404`. A listener whose surface listed `shelf` would answer `ShelveNote`'s path with something other than `404`, so the case can now fail for the defect it names.

The external-answer case also moved to `component_observe.rs` and is launched with its listeners handed over. Its inputs still hold in the tree:
- `served-http-cause` has the one component `probe`, `reached_by: network`.
- `ask` is `pub(super)` (`split_causes.rs:123`).
- The `approved` outcome is the external one (`approval.yaml:27`).

What I read: the 1 artifact, the round 3 body diffed against `component-process-observe.md.r1` (`diff`), plus the fixture and helper lines above in the tree at 6d220ff56.

What I could not establish: none. I did not run anything; the derived-route rule is from the documentation (`capabilities.md:168-172`), and I did not read the ESS generator.

```findings
[]
```
