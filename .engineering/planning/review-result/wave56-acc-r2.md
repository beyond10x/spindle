---
format: aep.planning-md/3
id: review-result:wave56-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 56
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
approve

All three round-1 findings are closed in the revised body.

- **Related-field view (was blocker 1):** the new `split-view` fixture (`cross-component-view-refused.md:173-208`) gives `Grants` a `{related: {via: resource_id, field: name}}` field and `LiveGrants` a `resource_id.state == Active` filter. `Holders` reads only its own source. This is modelled on the existing `related` fixture, whose views write the field the same way (`crates/spindle-host/tests/fixtures/related/domains/grants.yaml:46-60`). `Resource` has an `Active` initial state there. Each host case now states a before-state that follows from the tree (`:227-254`).
- **Writing rows on a split host (was blocker 2):** `IssueGrant` in the `related` model takes `resource_id` as input, stores it, and has no `related:` or `when_related:` (`related/domains/grants.yaml:24-43`). A split `grants` host can therefore take it, and the dangling reference is tolerated. The `related` tests already cover "names a row since removed". The fixture carries no existing-row check, so "no resource row exists anywhere" holds. The plan marks this as inferred and as medium confidence in `:432-433`.
- **Passing-before cases (was warning):** these are now named guards: `admit_without_a_component_names_no_view`, `a_refused_view_does_not_stop_the_process`, `a_local_view_is_served`, `one_process_serves_the_view_across_components`, and the one-host and `Surface::new` halves (`:252-254, :266-267, :300-308`).

Each non-guard case states its before and after in observable terms: the case would not compile, the status and body bytes differ, `"served"` differs, or there are no `not served` lines. The decided D3 B matches the Outcome and the `a_view_across_processes_is_named_at_start` case ("exactly two `not served` lines", `:275-279`). The ingress case calls `Surface::reaching(..).fixing_callers`, which exists (`surface.rs:1376`).

Read: `story:cross-component-view-refused` (1 of 1, the round-2 body file only). I read `split-run.md:85-107` in round 1 and did not re-read it. In the tree I read the `related` and `filter-through` fixtures, `supported.rs` `taking` and `foreign`, `Reaching::fixing_callers`, `unserved_views` in `main.rs`, `START_WITHIN` and the helpers in `front.rs`, and `Host::list_of`.

Not established: I did not run `aep plan artifact kinds` or `lifecycle`, and I did not verify that the compiler keeps `Resource` in the `Active` state at creation for `LiveGrants`. The `&["grants"]` in `:262` is a `&[String]` type detail for the implementor. The cross-crate fixture path and the `component-process-observe` collision on `component.rs` are out of my lane.

```findings
[]
```
