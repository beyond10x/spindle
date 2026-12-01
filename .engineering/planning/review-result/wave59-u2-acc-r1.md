---
format: aep.planning-md/3
id: review-result:wave59-u2-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 59 U2
relations:
- reviews: story:loaded-runner-writer-verdict-flake
revision: 1
---
needs-revision

- story:loaded-runner-writer-verdict-flake — the acceptance requires "40 idle and 40 reading commands" in each measurement, in the loaded case, the guard case and the sweep. No test asserts or prints that count, and the story forbids changing the file that would. `assert_not_paid_for` only requires `MIN_COMMANDS` (10) and prints counts only on failure. `small_view_not_paid_for` discards the vectors, and the guard line forbids touching `MIN_COMMANDS`. A passing run therefore shows 10 to 40 commands alike, and the sweep report "lists each run's counts" has no named source. The acceptance should name how 40 and 40 is read, for example an exact-count assertion in the new PostgreSQL measurement helper that stays in the tree. — .engineering/planning/story/loaded-runner-writer-verdict-flake.md:175-176 (also :182, :193; `adversary_concurrent_reads.rs:365-387`, `:410-415`)
- story:loaded-runner-writer-verdict-flake — nothing observes that the loaded case's `fresh()` component holds the 200 loans when the host opens, and the story excludes that case from the mutant check. A silent no-op write, such as the wrong component name or an empty `Write` list, would still pass both measurements on an empty store. The acceptance should require an observed count of `SMALL_VIEW_HELD` loans before the deadline starts, for example via `loans(&reader)` (`adversary_concurrent_reads.rs:99`). — .engineering/planning/story/loaded-runner-writer-verdict-flake.md:172-174 (and :189-190)
- story:loaded-runner-writer-verdict-flake — D4 A says one `### Fixed` entry in `CHANGELOG.md`, but the acceptance only bounds the diff to "only the two test files and `CHANGELOG.md`". A diff with no entry passes, so the transition from no entry to an entry is not checked. The acceptance should name the entry's presence. — .engineering/planning/story/loaded-runner-writer-verdict-flake.md:209 (D4 at :155-160)

**What I read:** 1 artifact (the body at the path in the brief, plus `aep plan artifact show story:loaded-runner-writer-verdict-flake`, which prints the older draft). I also read `postgres.rs:40-140` and `:310-460`, `adversary_concurrent_reads.rs:70-100`, `:225-420` and `host.rs:2005-2115` at 3f2f1d45, and the acceptance critic procedure and the critic rubric.

**What I could not establish:**
- Whether the local 19 ms sweep run fails on the base. The story infers a round-trip time from one CI run, and this is a prediction, not something I could read.
- Whether the 10 s time bound for the loaded case holds. Its estimate of 2.5 s plus 5.0 s leaves little room, and I did not run it.
- Out of my lane (design): `Host::reset_to` does more than write rows. It sets `reset_rows`, calls `hold` and `publish` on each store, and replaces the mint with `Seeded::avoiding_identities`. The story's "same rows `reset_to` writes" equivalence (`host.rs:2033-2106`) does not cover these. That is for the design critic, and it does not set my verdict.

```findings
- file: .engineering/planning/story/loaded-runner-writer-verdict-flake.md
  line: 175
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance requires each measurement to time 40 idle and 40 reading commands, but no test asserts or prints that count (assert_not_paid_for only requires MIN_COMMANDS of 10, small_view_not_paid_for discards the counts, and MIN_COMMANDS and that helper are frozen), so a pass is the same at 10 as at 40 and the sweep's per-run counts have no named source"
- file: .engineering/planning/story/loaded-runner-writer-verdict-flake.md
  line: 172
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance says the loaded case holds SMALL_VIEW_HELD loans written in one group before the host opens, but nothing observes that count and the loaded case is excluded from the mutant check, so a write that landed nothing would still pass both measurements"
- file: .engineering/planning/story/loaded-runner-writer-verdict-flake.md
  line: 209
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D4 A promises one Fixed entry in CHANGELOG.md but the acceptance only bounds the diff to the two test files and CHANGELOG.md, so a diff with no entry passes; the acceptance names no check that the entry exists"
```
