---
format: aep.planning-md/3
id: review-result:wave54-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:committed-events-survive-restart
revision: 1
---
needs-revision

- story:committed-events-survive-restart — the case `run_component::a_served_flag_with_component_is_refused` is said to fail before the change, but once `--state` leaves `REFUSED_WITH_COMPONENT` the edited case no longer names `--state`, so it passes on both sides and observes no transition. The acceptance should say which case shows that `--state` with `--component` used to be refused and is now taken, or drop the "fails before" claim. — <local path>
- story:test-step-headroom — "On each of the 20 attempts of the last item" does not say which item it means. The 20-attempt item sits three bullets further down and the last item is `task check`, so the check cannot be run as written. It should name the item, for example "the 20-attempt item above". — <local path>
- story:test-step-headroom — "its percent in `ess/kpi/test.json` follows the rule" names no value and no command that shows it. The rule belongs to `story:kpi-sampled-band-holds-runner-spread`, which is still active and not merged, and the other half of the sentence (`task check:kpi` passes) accepts any band that covers the spread. The acceptance should state the percent the rule gives for the measured spread, or a command that prints it. — <local path>

story:kpi-take-refuses-an-empty-measurement has no finding. Each acceptance line names a case, the exit code, the output text and a "fails before" state. It also carries guards for the two legitimate pass cases and for the CI call shapes.

What I read: 3 of 3 ids. I read the three bodies in full, from the brief's scratch paths because the store drafts are older. I checked them against the tree at 33363af34 with `git show` and `git grep`:
- `REFUSED_WITH_COMPONENT` at `run_component.rs:1013-1053` (27 entries, `--state` second);
- `kpi/baseline/test.json` (median 76299);
- the execute and settle paths in `host.rs` and `component.rs`;
- the `take.rs` assertions;
- `aep plan artifact show` for `story:run-one-component` (the acceptance convention) and `story:kpi-sampled-band-holds-runner-spread`.

What I could not establish:
- Whether the `a_key_set_that_empties_breaks_and_refills…` test (`adversary_w31_u4.rs:899`) can be brought under 2.5 s. D2 lists no parameter for its 5 s wait. The existing `refresh_seconds` setting may be the lever.
- Whether the 20 Gate attempts "of one commit" can be produced by re-runs. The brief does not say, and this is not in my lane.
- Whether the "fastest" and "slowest" attempts in the conformance-sum bound (`test-step-headroom.md:197-200`) are ranked by step time or by the group's own sum. I did not raise it as a finding.
- Out of my lane, for the other critics:
  - the D2 design of `test-step-headroom` leaves the 5 s key-set refresh test and the inferred-bound tests outside its named mechanisms;
  - the shared hunks in `component.rs`, `cli.rs`, `AGENTS.md` and `CHANGELOG.md` between the wave-54 stories.

```findings
- file: <local path>
  line: 181
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance says the edited case run_component::a_served_flag_with_component_is_refused fails before the change, but once --state leaves REFUSED_WITH_COMPONENT the case no longer names --state and passes on both sides, so it does not observe the transition; name the case that shows --state with --component was refused and is now taken, or drop the claim"
- file: <local path>
  line: 190
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "\"On each of the 20 attempts of the last item\" names no item: the 20-attempt item is not the last one in the list (the last is task check), so the check cannot be run as written; name the item"
- file: <local path>
  line: 207
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "\"its percent in ess/kpi/test.json follows the rule\" names no value and no command: the rule lives in the unmerged, active story:kpi-sampled-band-holds-runner-spread and task check:kpi passes for any band that covers the spread; state the percent the rule gives for the measured spread or a command that prints it"
```
