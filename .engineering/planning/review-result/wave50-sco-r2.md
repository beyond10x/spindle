---
format: aep.planning-md/3
id: review-result:wave50-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
approve

Round-1 finding (scope): resolved.
- `ind-sco-r1.md` found that `--scenario` and `--component` were dropped from the checked promise. `s1-acceptance.md:37-41` now has `the_variables_with_stdin_scenario_or_component_exit_2`. It runs each of `--stdin`, `--scenario <file>` and `--component <name>` twice, first with the event variables and then with `CLOUDSPEC_ESS_STATE_DIR` alone, and expects exit 2 naming the variable and the flag. That matches the promise carried in `s1-decisions.md:25-26` and the store draft's "refuse the variables as they refuse `[egress]`".
- The same file also covers the half-set single form (`s1-acceptance.md:34-36`), which the store draft promises as "naming the missing one".

Round-1 items marked out of lane, recorded here and not part of the verdict:
- IndexedDB (`s3-outcome.md:7-10`): resolved. The outcome now says IndexedDB has no case and rests on D1 A (no store change). The claim that was narrowed is now recorded.
- Timeout outside 1 to 30000 (`s1-acceptance.md:63-64`): not resolved. There are still only unit tests, with no process-level exit-2 case. D2 (`s1-decisions.md:24-25`) states the exit code. This belongs to the acceptance lens.

Promises traced:
- Vision: 5 promises (the outcome and O1 to O4) and 2 exclusions. The set reaches the outcome, O2 and O3, as in round 1. O1 and O4 belong to other stories in the graph.
- s1 store draft: 15 promises, 15 traced. The `[egress]` exits-2 line is replaced openly by D5 (`s1-decisions.md:55-59`).
- s3 store draft: 4 promises, 4 traced. The "refused as unsupported" alternative is dropped by D5 (`s3-decisions.md:41-44`) with a reason, and an alternative is not a gap.
- The round-2 additions stay inside the parent. These are the PostgreSQL case, the racing-creation case, the generated status pages and the merge order. The same vision outcome ("executes the model's commands") and the same stories carry them.
- Nothing lands in the vision's exclusions. The two stories do not claim the same outcome, and `story:decimal-text-in-dead-letters-and-replay` is left out on the wave page (`wave-50.md:16-20`).

**What you read:** `vision:spindle` and both story drafts with `aep plan artifact show`, all ten plan files (`s1-*`, `s3-*`) plus their `.r1.md` diffs, `wave-50.md`, `approval.md`, `ind-sco-r1.md` and `sco-r2.md`. I read `critic-rubric.md` and `plan-critic-scope.md`. I did not re-run `aep plan artifact graph`; round 1 had it and nothing in the set changed relations.

**What you could not establish:**
- The store drafts of both stories still carry the pre-plan text: the s1 `[egress]` exits-2 line and the s3 "refused as unsupported" branch. I judged the plan files, as the brief says, but the store needs the update before approval. This is not a plan defect.
- Out of my lane (acceptance): the timeout exit-2 case above.
- Out of my lane (design): the claim that no retry exists (`s3-decisions.md:33-35`). I did not check the code at 49631a56b.

```findings
[]
```
