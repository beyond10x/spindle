---
format: aep.planning-md/3
id: review-result:wave59-u2-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 59 U2
relations:
- reviews: story:loaded-runner-writer-verdict-flake
revision: 1
---
approve

I read the revised body against the round 0 copy and checked its new claims in the tree at 3f2f1d45.

- **My finding is answered.** The shared PostgreSQL measurement now asserts `loans(&reader)` equals `held` and that `reader.list(LOANS)` answers `held` rows before the deadline starts (revised body, Acceptance). Both PostgreSQL cases call it, so the loaded case can no longer pass on a reader that sees an empty store.
- **What replaces `reset_to`'s `hold()` and `publish()` is real.** `Counted::new` counts the rows from the store and calls `publish()` itself (`crates/spindle-host/src/host/rows.rs:246-267`). `Host::supplied` builds each supplied store through it (`host.rs:1340`).
- **The mint claim holds.** The host opens with `mint: Box::new(UuidV4)` and no seed (`host.rs:1459-1460`). `Join` takes its member's identity from its input, `member_id` (`crates/spindle-host/tests/fixtures/rows/domains/loans.yaml:156-170`), so it mints nothing.
- **The seam is checked.** `reader.list` and `reader.rows` exist (`host/reader.rs:370`, `:171`). `LOANS` is `lending.loans.LoanCard` (`adversary_concurrent_reads.rs:28`). `BLOCK * BLOCKS` is 40 per mode (`:235-262`). The helper's strict 40-count assertion stays consistent with D1's stated limit of about 40 ms a round trip, where the lane's 15 s bound fails the case anyway.
- **The shape is still sound.** There is one item, no edges to walk and no cycle. The shared helper keeps `small_view_not_paid_for` as the memory path, so no abstraction is split. D1 B stays as the fallback.
- **Walk:** 2 edges in the store (`serves` to the vision, no `depends_on`), plus the 4 implemented related stories read outside the set. I traced 0 acceptance reads to a producer in the set.
- **The two items I left to other critics are addressed.** The `CHANGELOG.md` collision with U1 is now stated in "Would collide with". The 19 ms base-failure claim has a fallback of 26 ms and 33 ms failing on the base, so neither stays open.

```findings
[]
```
