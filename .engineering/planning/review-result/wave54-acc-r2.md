---
format: aep.planning-md/3
id: review-result:wave54-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:kpi-take-refuses-an-empty-measurement
- reviews: story:committed-events-survive-restart
revision: 1
---
approve

All three round-1 findings are resolved, and I found nothing new in the revision.

- **Refusal case (`story:committed-events-survive-restart`).** `run_component::a_served_flag_with_component_is_refused` is now a guard that passes before and after (`committed-events-survive-restart.md:200-206`). The new case `split_restart::state_is_taken_with_component` carries the transition (`:189-193`). Today `run --component archive --state <dir>` exits 2 naming `--state` and prints nothing on stdout. After the change it prints its listening line, leaves `<dir>/archive.sqlite` and exits 1 naming `desk`. That is a state you can observe on both sides.
- **"The last item" (`story:test-step-headroom`).** The vague reference is gone. The 15-test item and the conformance-sum item now say "each attempt of 'the step on the integration commit'" (`test-step-headroom.md:236-238`, `:249-251`). That item (`:252-254`) names its 20 attempts, the wave 54 integration commit (D4, `:198-209`), and the 90 s line.
- **KPI percent (`story:test-step-headroom`).** The rule is now spelled out in D4 as `ceil(150 * max(max - median, median - min) / median)`, merged with wave 53 (`:203-205`). The acceptance requires the spread of 20 runs, a median under 76299, the percent quoted in the report, and the output line that prints it (`:257-260`).
- **Revision additions.**
  - The planned times per case in `committed-events-survive-restart.md` (`:161-196`) are labelled inferred. The report is to give the measured `PASS` time.
  - The 15-of-16 carve-out for the console case is stated in D2 (`test-step-headroom.md:157-158`) and in Not-in-this-story (`:338`), and Why § 2 (`:82`) says why.
  - `story:kpi-take-refuses-an-empty-measurement` is unchanged from round 1, which already had no finding.

What I read: 3 of 3 ids (the two revised bodies in full, plus the unchanged kpi-take body). I compared `diff` of each `*.r1.md` against its revision and re-read the acceptance sections. I confirmed the new refusal case against the earlier `cli.rs:1300-1301` reading and the `REFUSED_WITH_COMPONENT` array.

What I could not establish:
- Whether the 20 Gate attempts of the integration commit can be produced by re-runs. This is not in my lane.
- Whether the 5 s key-set refresh test in `adversary_w31_u4.rs:899` can reach under 2.5 s. D2 now covers it as "15 tests other than the console case", but I did not check which setting does it.
- Out of my lane, for parallel-safety:
  - `committed-events-survive-restart.md:204` and `:362-364` say both stories edit the `REFUSED_WITH_COMPONENT` array and its length.
  - `test-step-headroom.md:153`, `:263` and `:327` say headroom leaves that array and `cli.rs` untouched.
  - Story 1's wording is safe either way, since it removes `--state` by name, but the two bodies disagree on whether headroom touches the array.

```findings
[]
```
