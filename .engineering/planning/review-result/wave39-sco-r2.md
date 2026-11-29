---
format: aep.planning-md/3
id: review-result:wave39-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 39
relations:
- reviews: story:process-tests-hold-their-ports
- reviews: story:stdin-sigterm-cleanup-steady
- reviews: story:feed-wait-under-load
- reviews: story:store-and-kernel-durations
- reviews: story:readiness-test-steady-under-load
revision: 1
---
needs-revision

Story verdicts:
- story:process-tests-hold-their-ports — approve
- story:stdin-sigterm-cleanup-steady — needs-revision (warning)
- story:feed-wait-under-load — approve
- story:store-and-kernel-durations — approve
- story:request-histogram-operation-labels — approve (the draft carved out of the split)
- story:admission-durations — approve (the other draft carved out of the split)
- story:readiness-test-steady-under-load — approve

Findings:

story:stdin-sigterm-cleanup-steady — D2 B adds a new test-only pause to `main.rs`, read from an environment variable. It is neither in the filed story nor in "Accepted additions", and it replaces the filed story's "or a written finding that none was found in 50 runs" exit. Name the hook as a third accepted addition and say that exit is dropped, or let a 0-of-50 result end in the finding as filed — .engineering/planning/story/stdin-sigterm-cleanup-steady.md:49-53,62-71,107-109 (filed exit: `git show 9e4fdd80f:.engineering/planning/story/stdin-sigterm-cleanup-steady.md:26-27`)

Round 1 findings:
- **Resolved, process-tests:** the match-bound change is now its own "Accepted additions" section (:53-67), and the Outcome names only ports (:18-21).
- **Resolved, stdin:** the exit-143 assertion and the doc-comment rewrite are in their own "Accepted additions" section (:62-71). The fix and the `CHANGELOG.md` entry are now gated on a red run (:49-53,60). That resolves the unconditional-fix finding, apart from the D2 B point above.
- **Resolved, feed-wait:** "fails at once when none is" is gone (:30, D1 at :118-122). The gate-script case and `scripts/gate-scripts.adversary-test.sh` are gone from the Acceptance and the Scope (:9-22,56-76).
- **Resolved, store-and-kernel:** the timing report is dropped (D4 at :162-163, no acceptance bullet).

The three-way split loses no outcome. I extracted 7 promises from the filed `story:store-and-kernel-durations` and traced all 7:

| Promise | Claimed by |
|---|---|
| Request histogram gains `domain`, `kind` and `name` of the routed operation, empty when unrouted | `story:request-histogram-operation-labels` (:122-126,137-148) |
| Command decision histogram, store time excluded | `story:store-and-kernel-durations` (:55-57,73-76) |
| Store read and append histograms | `story:store-and-kernel-durations` (:58-60,70-72) |
| Admission gauge, one sample per component, does not move | `story:admission-durations` (:38-40,51-52) |
| `spindle_command_duration_seconds` stays | `story:store-and-kernel-durations` (:62,90-94) |
| Records with a start instant | `story:store-and-kernel-durations`, store and decision only (:63-64,77-82,164) |
| `/__spindle/metrics/families` lists the new families | all three, each through `the_families_are_the_specified_families` (:83-85; admission :53-55; request histogram :145-146) |

The request-histogram and admission drafts claim nothing beyond what moved. Nothing is claimed twice: `SPECIFIED_LABELS` is U4's (:153-154) and the request-histogram draft says so (:177-178). For the epic's part, 5 promises (`epic:runtime-observability-depth:24-26`: ingress, decision, store read and append, admission once per component) are traced to 5.

What I read: 7 stories and the round 1 report. I also read `epic:runtime-observability-depth`, `story:request-span-tree` (:36-56), `.engineering/waves/wave-39.md`, the filed versions of 3 stories at 9e4fdd80f, commit 52bf1b526's message and `ess/domains/observe.yaml` (`MetricLabelKind`, which already has `console`). I read the files directly because the `aep plan artifact` verbs were not invoked.

What I could not establish:
- **Ingress Record, unclaimed:** `story:store-and-kernel-durations` D6 limits `started` to `Record::Stored` and `Record::Decided` (:164). The filed story promised "each timing is also emitted as a telemetry Record with its start instant". Neither the request-histogram draft nor the admission draft claims an ingress Record. `story:request-span-tree` builds its ingress root span from the request's own record (:44,52), so I did not count this as a gap. I left the narrowing out of the findings, as in round 1. The span-tree story's author should confirm where the ingress start instant comes from.
- **Moved load proofs:** the dropped 20-run load proofs (readiness D1, `story:process-tests-hold-their-ports` D5, and "under load" in the stdin story) are stated openly, in the commit body or a decision line. I did not count them as silent narrowings.
- **Epic delivery table:** it lists neither new draft (`.engineering/planning/epic/runtime-observability-depth.md:95-109`). That is epic currency, outside this set.
- **Other lanes:** the 120 s feed ceiling against the 60 s test kill, the `Instant::now()` overhead and the parallel safety of the three stories that edit `metrics.rs` are out of my lane.

```findings
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 49
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D2 B adds a test-only pause read from an environment variable in main.rs, which is neither in the filed story nor in Accepted additions, and it replaces the filed 'written finding if none reproduces in 50 runs' exit; name it as an accepted addition and say that exit is dropped, or keep the exit"
```
