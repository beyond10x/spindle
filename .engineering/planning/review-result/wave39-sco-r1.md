---
format: aep.planning-md/3
id: review-result:wave39-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 39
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
- story:process-tests-hold-their-ports — needs-revision (warning)
- story:stdin-sigterm-cleanup-steady — needs-revision (warning)
- story:feed-wait-under-load — needs-revision (warning)
- story:store-and-kernel-durations — needs-revision (warning)
- story:request-histogram-operation-labels — approve
- story:readiness-test-steady-under-load — approve

The split itself is clean. Every outcome of the original `story:store-and-kernel-durations` is claimed exactly once, and nothing is left over from the epic's claimed part. The findings are additions beyond what a story asked, plus one promise made unconditional.

Findings:

story:process-tests-hold-their-ports — the Outcome's second sentence ("Every wait in the two files ends before the runner's 60 s kill") and the compile-time-assert acceptance add a match-bound change the filed story never asked for (its Outcome and Acceptance name only ports); name it as a separate outcome the coordinator accepted, or drop it — .engineering/planning/story/process-tests-hold-their-ports.md:21-22,48-49 (original asks only ports: `git show 9e4fdd80f:.engineering/planning/story/process-tests-hold-their-ports.md:11-15`; D4 at :92)

story:stdin-sigterm-cleanup-steady — the original made the fix and the `CHANGELOG.md` cause conditional on reproduction ("If reproduced: the cause in the `CHANGELOG.md` entry"). The draft makes the fix (D1) and a `### Fixed` entry naming the cause unconditional, although its own Why says "not yet a reproduction" and a 0-of-50 result is allowed; the CHANGELOG acceptance must be conditional on a red reproduction, or the story must say it fixes the race without one — .engineering/planning/story/stdin-sigterm-cleanup-steady.md:36-37,43-44,51-52

story:stdin-sigterm-cleanup-steady — the exit-143 assertion and the doc-comment rewrite (D3, D4, acceptance 5) are in neither the original outcome nor its acceptance; either say they are accepted additions or drop them — .engineering/planning/story/stdin-sigterm-cleanup-steady.md:48-50,89-90 (the test today at crates/spindle-cli/tests/spindle-cli/adversary_unserved.rs:349-377)

story:feed-wait-under-load — the Outcome's "fails at once, naming that transaction's absence, when none is" is a new behaviour. The filed story asked only that the test "does not depend on the event feed publishing within a fixed 30 s", so the clause and the test `a_feed_read_fails_at_once_when_no_older_transaction_withholds` reach beyond it — .engineering/planning/story/feed-wait-under-load.md:30-31,52-53 (original at `git show 9e4fdd80f:.engineering/planning/story/feed-wait-under-load.md:11-13`)

story:feed-wait-under-load — the `scripts/gate-scripts.adversary-test.sh` case that guards the nextest ordering is a new guard nobody asked for. The scheduling change itself traces to the cause in the Why, but a gate case for it does not, and it adds a file to the story's scope — .engineering/planning/story/feed-wait-under-load.md:60-62,89-90

story:store-and-kernel-durations — the acceptance "The unit reports the time of one rally command sequence before and after the change, measured without the pool, with the number of `Instant::now()` calls added per command" (D4) is a new deliverable. Neither the original story nor the epic asks for it; drop it or mark it as the coordinator's addition — .engineering/planning/story/store-and-kernel-durations.md:84-86,115-116

Count for the split: I extracted 7 promises from the original `story:store-and-kernel-durations` (ingress labels, command decision, store read and append, admission gauge, the existing histogram stays, telemetry Records with a start instant, families route lists the new families) and traced all 7. Five of them are in the narrowed story: ingress is `story:request-histogram-operation-labels`, and the Records promise is narrowed in the Outcome and in D6 to store and decision only. For the epic's claimed part (ingress, command decision, store read and append, admission once per component) I extracted 5 promises and traced 5. The request-histogram story adds nothing beyond the moved part, and its 4 acceptance lines are the original's two ingress tests plus the aggregated-scrape and families.json checks.

Not findings:
- The `MetricLevel` admission-summary reword (D5) is a forced consequence of adding an admission gauge.
- Dropping `crates/spindle-kernel/src/execute.rs` from the scope is argued in the body (store reads all go through `CountingStore`).
- Readiness: ceb90c3e4 is an ancestor of HEAD. `Seeding::end` publishes at `seed.rs:926` before the end line at `:939-948`, and `seed/readiness.rs:136` asserts 503. The 20-run load proof moved to the commit message (D1, `readiness-test-steady-under-load.md:70-71`); it is stated openly, so I did not count it as a silent narrowing.

What I read: 6 stories (original at 9e4fdd80f against the tree), `epic:runtime-observability-depth`, `story:request-span-tree`, `.engineering/waves/wave-39.md`, and spot checks in `metrics.rs`, `sqlite.rs`, `main.rs`, `seed.rs`, `adversary_processes.rs`, the `processes.rs` and `adversary_processes2.rs` `MATCH_WITHIN` lines, and `git merge-base --is-ancestor`. I read the files directly because the `aep plan artifact` verbs were not invoked.

What I could not establish:
- Whether the coordinator's "every default A" decisions count as the operator's acceptance of the additions above.
- The epic's delivery table (`.engineering/planning/epic/runtime-observability-depth.md:99`) has no row for `story:request-histogram-operation-labels`. That is epic-body currency, outside this set.
- Checkability of the acceptances, parallel safety (the shared `metrics.rs` and `families.json` ordering) and design coherence belong to other critics; I did not judge them.

```findings
- file: .engineering/planning/story/process-tests-hold-their-ports.md
  line: 21
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the Outcome's wait-bound sentence and the compile-time-assert acceptance (lines 48-49) add a match-bound change the filed story never asked for; it asked only that ports be held until the child binds"
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 51
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the original made the fix and the CHANGELOG cause conditional on reproduction; the draft makes both unconditional while its Why says the race is not yet reproduced and a 0-of-50 result is allowed"
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 48
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the exit-143 assertion and the doc-comment rewrite (D3, D4) are in neither the original outcome nor its acceptance"
- file: .engineering/planning/story/feed-wait-under-load.md
  line: 30
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the Outcome's 'fails at once, naming that transaction's absence, when none is' is a new behaviour; the filed story asked only that the test not depend on a fixed 30 s wait"
- file: .engineering/planning/story/feed-wait-under-load.md
  line: 60
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the scripts/gate-scripts.adversary-test.sh case guarding the nextest ordering is a new guard and a new scope file that nothing in the filed story asked for"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 84
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the before-and-after command-sequence timing report with the added Instant::now() count (D4) is a deliverable neither the original story nor the epic asks for"
```
