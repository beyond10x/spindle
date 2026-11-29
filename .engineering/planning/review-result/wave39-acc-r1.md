---
format: aep.planning-md/3
id: review-result:wave39-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 39
relations:
- reviews: story:process-tests-hold-their-ports
- reviews: story:stdin-sigterm-cleanup-steady
- reviews: story:feed-wait-under-load
- reviews: story:store-and-kernel-durations
- reviews: story:readiness-test-steady-under-load
revision: 1
---
needs-revision

Per story: process-tests-hold-their-ports needs-revision, stdin-sigterm-cleanup-steady needs-revision, feed-wait-under-load needs-revision, store-and-kernel-durations needs-revision, readiness-test-steady-under-load approve, request-histogram-operation-labels needs-revision (a warning on a draft).

All paths below are relative to `<local path>`.

- story:process-tests-hold-their-ports — warning — the acceptance bounds "the other waits of a case" without naming them or the assert's formula, yet processes.rs has sequential 30 s waits (`:179, :265, :322`) and adversary_processes2.rs has a 60 s player deadline (`:380`) equal to the kill — `.engineering/planning/story/process-tests-hold-their-ports.md:48`
- story:process-tests-hold-their-ports — warning — "held until the child binds" is checked by no named test; the two structural tests are named only for "fail when two cases share a host", while the held check (`bind 127.0.0.1:P` fails) sits at `adversary_processes.rs:490-511` and is not required — `.engineering/planning/story/process-tests-hold-their-ports.md:40`
- story:process-tests-hold-their-ports — warning — "a 1-minute load of at least 40 ... a run at a lower load does not count" cannot be met on demand, because D5 forbids a load generator, so the bullet may never be closeable — `.engineering/planning/story/process-tests-hold-their-ports.md:50`
- story:stdin-sigterm-cleanup-steady — blocker — the transition is missing: "0 of 50 is recorded as a finding" lets the story close when the new test never fails on the unchanged `main.rs`, so "passes 50 of 50 with the fix" reads the same before and after the fix — `.engineering/planning/story/stdin-sigterm-cleanup-steady.md:43-45`
- story:stdin-sigterm-cleanup-steady — warning — "signals each at once and after short random delays" gives no seed and no recorded delays, so a red run cannot be repeated; "under load" at `:45` names no load figure, where story:process-tests-hold-their-ports names one — `.engineering/planning/story/stdin-sigterm-cleanup-steady.md:42`
- story:stdin-sigterm-cleanup-steady — warning — the Outcome promises exit 143 "before its store opens", but a signal before the handler thread starts (`main.rs:1022`, after the tempdir at `:1021`) ends the run by the default SIGTERM disposition, not 143, and leaks the tempdir; no bullet says what is required then — `.engineering/planning/story/stdin-sigterm-cleanup-steady.md:21`
- story:stdin-sigterm-cleanup-steady — warning — one bullet holds three independent outcomes: exit 143, a rewritten doc comment, and 20 of 20 in the full `spindle-cli` run — `.engineering/planning/story/stdin-sigterm-cleanup-steady.md:48`
- story:feed-wait-under-load — warning — the Outcome says the read "keeps waiting while an older write transaction is open", but no bullet says what ends the wait when that transaction never closes; the old 30 s failure was the only bound — `.engineering/planning/story/feed-wait-under-load.md:30`
- story:feed-wait-under-load — warning — "an error that says so" names no text to check, and "older write transaction" in the Outcome and CHANGELOG bullet conflicts with the open question of write versus any transaction (`postgres.rs:1385` against `:1395`) — `.engineering/planning/story/feed-wait-under-load.md:53`
- story:store-and-kernel-durations — warning — "domain and name empty on the new families" cannot hold for `spindle_admission_duration_seconds`, whose only label is `component` — `.engineering/planning/story/store-and-kernel-durations.md:101`
- story:store-and-kernel-durations — warning — the Outcome says store and decision timings are both emitted as `Record`s with a start instant (`:77`, D6 `:187`), but only `Record::Stored` has a bullet; `Record::Decided` has none — `.engineering/planning/story/store-and-kernel-durations.md:92`
- story:store-and-kernel-durations — warning — the cited location of the byte-for-byte test is wrong: `metrics.rs:848` is inside the aggregated test and `the_exposition_is_written_byte_for_byte_as_before` is at `metrics.rs:1004`. The bullet also never says whether that test passes unchanged once four families join the exposition — `.engineering/planning/story/store-and-kernel-durations.md:103`
- story:store-and-kernel-durations — warning — "a command that makes few appends" is undefined, and the decision `_sum` stays "below the sleep" only if the decision takes under 50 ms, which a loaded host can break; the bullet names neither the append count nor a margin — `.engineering/planning/story/store-and-kernel-durations.md:87`
- story:store-and-kernel-durations — warning — the unit edits the website family table, `docs/design/observe.md`, README and CHANGELOG (Scope `:154-155`), but no bullet says what they must say, so the documents cannot be checked — `.engineering/planning/story/store-and-kernel-durations.md:154`
- story:request-histogram-operation-labels — warning — the Outcome says a `console` request has an empty `name`, but the acceptance tests only the unrouted case (`an_unrouted_request_has_an_empty_name`) — `.engineering/planning/story/request-histogram-operation-labels.md:49`

**What I read:** all 6 ids, whole bodies, with `aep plan artifact show` for each. I also read `wave-39.md` and the lifecycle of `story`. In the tree I checked the cited code and tests:
- `processes.rs`, `adversary_processes.rs` and `adversary_processes2.rs`;
- `main.rs:1015-1195` and `adversary_unserved.rs`;
- `sqlite.rs:1218-1270`, the kernel `postgres.rs` and `events_range.rs`;
- `.config/nextest.toml` and the `check:postgres` task in `Taskfile.yml`;
- `metrics.rs`, `seed.rs:915-950` and `seed/readiness.rs`.

For story:readiness-test-steady-under-load I confirmed that ceb90c3e4 is an ancestor of HEAD and that `seed.rs:926` comes before `:939`. I also confirmed that the 7 tests sit at the cited lines and that the 503 assertion is at `readiness.rs:136`. The rest of its acceptance is one observable pool run plus recorded evidence.

**What I could not establish:**
- Whether the story:feed-wait-under-load and story:process-tests-hold-their-ports load runs are achievable on this host.
- That the "0 of 50" red-run count in story:stdin-sigterm-cleanup-steady is not already known, because the Why says the race is "a reading of the code, not yet a reproduction".
- Whether `record::a_store_call_is_recorded_with_its_start` lives in `record.rs`; that file is only inferred.

**Out of my lane:**
- story:feed-wait-under-load: "fails at once when none is" may race a transaction that ends between the feed read and the check; that is design.
- story:readiness-test-steady-under-load: the title says "on a loaded workstation", but D1 closes on a single unloaded pool run plus the commit message's own load evidence. I took that as a deliberate decision, not a finding.
- story:store-and-kernel-durations: the "report the time before and after" bullet has no threshold, so any figure passes; whether that is ambitious enough is not mine to judge.
- story:feed-wait-under-load, `:57` and `:102`: the "Decided when scoped" notes say "acceptance 1/2" in the old numbering and are stale; it does not set my verdict.

```findings
- file: .engineering/planning/story/process-tests-hold-their-ports.md
  line: 48
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:process-tests-hold-their-ports — the acceptance bounds 'the other waits of a case' without naming them or the assert's formula, yet processes.rs has sequential 30 s waits and adversary_processes2.rs a 60 s player deadline equal to the kill"
- file: .engineering/planning/story/process-tests-hold-their-ports.md
  line: 40
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:process-tests-hold-their-ports — 'held until the child binds' is checked by no named test; the structural tests are named only for two cases sharing a host, while the held check at adversary_processes.rs:490-511 is not required"
- file: .engineering/planning/story/process-tests-hold-their-ports.md
  line: 50
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:process-tests-hold-their-ports — a 1-minute load of at least 40 with no load generator (D5) cannot be met on demand, so the bullet may never be closeable"
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 43
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "story:stdin-sigterm-cleanup-steady — the transition is missing: '0 of 50 is recorded as a finding' lets the story close when the new test never fails on the unchanged main.rs, so 'passes 50 of 50 with the fix' reads the same before and after the fix"
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 42
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:stdin-sigterm-cleanup-steady — 'short random delays' gives no seed and no recorded delays, so a red run cannot be repeated, and 'under load' at :45 names no load figure"
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 21
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:stdin-sigterm-cleanup-steady — the Outcome promises exit 143 before the store opens, but a signal before the handler thread starts (main.rs:1022, after the tempdir at :1021) gives the default SIGTERM exit and leaks the tempdir, and no bullet says what is required then"
- file: .engineering/planning/story/stdin-sigterm-cleanup-steady.md
  line: 48
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:stdin-sigterm-cleanup-steady — one bullet holds three independent outcomes: exit 143, a rewritten doc comment, and 20 of 20 in the full spindle-cli run"
- file: .engineering/planning/story/feed-wait-under-load.md
  line: 30
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:feed-wait-under-load — the Outcome says the read keeps waiting while an older write transaction is open, but no bullet says what ends the wait when that transaction never closes"
- file: .engineering/planning/story/feed-wait-under-load.md
  line: 53
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:feed-wait-under-load — 'an error that says so' names no text to check, and 'older write transaction' conflicts with the open write-versus-any question (postgres.rs:1385 against :1395)"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 101
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:store-and-kernel-durations — 'domain and name empty on the new families' cannot hold for spindle_admission_duration_seconds, whose only label is component"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 92
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:store-and-kernel-durations — the Outcome (:77) and D6 (:187) say Stored and Decided both carry a start instant, but only Record::Stored has a bullet; Record::Decided has none"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 103
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:store-and-kernel-durations — metrics.rs:848 is inside the aggregated test; the_exposition_is_written_byte_for_byte_as_before is at metrics.rs:1004, and the bullet does not say whether it passes unchanged once four families join the exposition"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 87
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:store-and-kernel-durations — 'a command that makes few appends' is undefined and the decision _sum below 50 ms depends on host load, so the bullet names neither an append count nor a margin"
- file: .engineering/planning/story/store-and-kernel-durations.md
  line: 154
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:store-and-kernel-durations — the unit edits the website family table, docs/design/observe.md, README and CHANGELOG, but no bullet says what they must say"
- file: .engineering/planning/story/request-histogram-operation-labels.md
  line: 49
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "story:request-histogram-operation-labels — the Outcome says a console request has an empty name, but the acceptance tests only the unrouted case"
```
