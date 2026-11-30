---
format: aep.planning-md/3
id: review-result:wave50-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
needs-revision

The set claims all the vision's promises that it reaches, and no item claims anything the vision excludes. One promise from the s1 draft is narrowed without a recorded decision.

- story:run-reads-cloudspec-events-environment — the s1 draft's "`run --stdin`, `--scenario` and `--component` refuse the variables as they refuse `[egress]`" is carried in D2 for all three flags, but the acceptance has a refusal case for `--stdin` only, so `--scenario` and `--component` are dropped from the checked promise with no decision saying so. The plan's acceptance and decisions text should either name the three flags (the way `cloudspec_environment.rs:587-595` does for the token) or record why only `--stdin` is checked — `<local path>` (promise at `s1-decisions.md:25-26`; draft acceptance via `aep plan artifact show story:run-reads-cloudspec-events-environment`)

**What you read:** I read the vision, both story drafts and the ten plan files in `w50/plan/` (`s1-*`, `s3-*`, `s2-finding.md`), plus `wave-50.md`, `approval.md`, the same-session `sco-r2.md` and the critic rubric. I ran `aep plan artifact show` on `vision:spindle` and both stories, and `aep plan artifact graph`. I checked code at 49631a56b with `git show` (`main.rs:95-140`, `cloudspec.rs:20-75`, the `Taskfile.yml` and gate-script lines, the `status.rs` rows).

Promise counts:
- **Vision:** 5 promises (the outcome plus O1 to O4) and 2 exclusions. s1 traces to O2 and O3 and to the outcome. s3 traces to the outcome ("executes the model's commands"). O1 and O4 belong to other stories in the graph, not to this set.
- **s1 draft:** 15 promises extracted (5 in the outcome, 10 acceptance lines). 14 traced to an item. 1 narrowed, the finding above. The draft's "exits 2 for an event named both by the variable and by `[egress]`" is replaced by D5 and its acceptance case, and the plan says so openly (`s1-decisions.md:55-59`).
- **s3 draft:** 4 promises extracted (the outcome and 3 acceptance lines). 4 traced. The draft's alternative branch "refused as unsupported" is dropped by D5 with a stated reason, and an alternative is not a gap.

Nothing in either item lands in the vision's exclusions: service-sdk output and hand-authored capability lists are untouched. The two items do not claim the same outcome. Leaving out `story:decimal-text-in-dead-letters-and-replay` is recorded on the wave page and in `s2-finding.md`.

**What you could not establish, or left to other lenses:**
- The store drafts of both stories still carry the old text. The s1 draft has the "exits 2" `[egress]` line that D5 replaces, and the s3 draft has the "refused as unsupported" branch. I judged the plan files, as the brief says, but the store needs updating before approval.
- Out of my lane (acceptance): the s3 outcome claims the re-key holds in the browser's IndexedDB store, and no acceptance case runs on it (`s3-outcome.md:7-8`, `s3-acceptance.md`). The s1 draft's "a timeout outside 1 to 30000 exits 2" has unit tests only, with no process-level exit case (`s1-acceptance.md:53-54`).
- Mild unease, not a finding: s1 sets event delivery from environment variables, outside the environment document that O2 names. The implemented `story:run-reads-cloudspec-environment` already did this for the trusted caller under the same vision, so I treat it as settled precedent.
- I did not check whether the kernel actually retries on `StoreError::Conflict` as `s3-decisions.md:30-32` states. That is the design lens.

```findings
- file: <local path>
  line: 28
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the draft promise that run --stdin, --scenario and --component refuse the variables is carried in D2 for all three flags (s1-decisions.md:25-26) but the acceptance checks --stdin only, narrowing it with no decision recorded; name all three flags in the acceptance or record why only --stdin is checked"
```
