---
format: aep.planning-md/3
id: review-result:wave56-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 56
relations:
- reviews: story:cross-component-view-refused
revision: 1
---
needs-revision

- story:cross-component-view-refused — the host cases and `reads_reaching_names_the_view` name `access.grants.Grants` as "a related field over `access.resources.Resource`", but in the fixture it has no related field, so it reads only `access.grants.Grant`. Every field is plain and `resource_name` is stored. The view is never refused, `reads_reaching` passes it, and the cases cannot fail before the change. The one_host guard passes for the wrong reason. The Scope lists no edit to `tests/fixtures/cross-component-reads`. Fix: name the fixture edit that adds a `{related: {via, field}}` field to a view, or move these cases to `split-view` — plan `cross-component-view-refused.md:183-184, 187-198`; `crates/spindle-host/tests/fixtures/cross-component-reads/domains/grants.yaml:97-111` (the only `related:` entries are in commands, `:40` and `:60`).
- story:cross-component-view-refused — `a_split_host_refuses_it_whatever_the_rows_hold` needs "one grant with an empty `resource_id` and one naming a resource" in `split_host(…, "grants")`, and the body names no way to write them. Both commands of the fixture read the catalogue (`IssueGrant` `:40`, `IssueNamedGrant` `:60`). A split host refuses both, leaving 0 grant rows (`cross_component_reads.rs:372-393`). The "before the change" answer `catalogue is not running` is therefore unreachable. The same gap is in the CLI case `the_refused_view_answers_501` (`:219-220`, "after a command wrote a row naming the other component's entity"), because D4's fixture (`:166-172`) lists no command that writes a plain reference — plan `:191-193, 219-220`.
- story:cross-component-view-refused — the preamble says "Each case fails before the change, or is named a guard". `a_local_view_is_served` passes before the change, as does the `admit` half that prints none without `--component`, and neither is named a guard. Name them guards, or give the first a before-state — plan `:226-229`.

Read: `story:cross-component-view-refused` (1 of 1, plan body file only; the store draft is older and was not read). Also read the plan-critic-acceptance procedure and rubric and the epic acceptance (`split-run.md:85-107`). In the tree at 8054cd589 I read the host fixture and test file, the `Surface` view arm and report, `component.rs` `ingress`, and `Route::not_served`.

Not established: I did not run `aep plan artifact kinds` or `lifecycle`. I did not verify that ESS admits a view whose source another component owns (the plan marks it low confidence). I did not confirm that the front's `"served"` row carries the refusal text, since `console.rs:559` is only the boolean. Out of my lane: the cross-crate fixture path from `spindle-ingress` to `spindle-cli/tests/fixtures`, and the `component-process-observe` collision on `component.rs`.

```findings
[
  {"file": ".engineering/planning/story/cross-component-view-refused.md", "line": 183, "category": "acceptance", "severity": "blocker", "verdict": "needs-revision", "origin": "introduced", "message": "The host cases and reads_reaching_names_the_view use access.grants.Grants as a related-field view over access.resources.Resource, but the fixture view has only plain fields (grants.yaml:97-111). It reads only its own source, so it is never refused, the cases cannot fail before the change, and no fixture edit is in Scope."},
  {"file": ".engineering/planning/story/cross-component-view-refused.md", "line": 191, "category": "acceptance", "severity": "blocker", "verdict": "needs-revision", "origin": "introduced", "message": "a_split_host_refuses_it_whatever_the_rows_hold needs grant rows in split_host(grants), but both fixture commands read the catalogue and are refused there (cross_component_reads.rs:372-393), so the stated before-state (catalogue is not running) cannot be produced. The CLI case at :219-220 has the same gap, since D4's fixture names no command that writes a plain reference."},
  {"file": ".engineering/planning/story/cross-component-view-refused.md", "line": 226, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "a_local_view_is_served, and the admit-without---component half of :228-229, pass before the change but are not named guards, against the rule at :178 that each case fails before or is named a guard."}
]
```
