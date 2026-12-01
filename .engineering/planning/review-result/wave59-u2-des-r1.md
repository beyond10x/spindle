---
format: aep.planning-md/3
id: review-result:wave59-u2-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 59 U2
relations:
- reviews: story:loaded-runner-writer-verdict-flake
revision: 1
---
needs-revision

I read the story body, the test files, `host.rs` `reset_to`/`load`, the store trait and `CHANGELOG.md` at 3f2f1d45. I walked 2 edges in the store (`serves` to the vision, no `depends_on`) and went outside the set to the four related stories the body cites. They are implemented and no edge runs from them to this story. `aep plan artifact validate` reports `valid`. No cycle, chain or horizontal slice, and one item is not a split abstraction. I traced 0 acceptance reads to a producer in the set, because no sibling in the set produces state it reads.

One finding, at the seam the story creates when it splits setup from measurement. D1 A writes the loans into the bare store before `Host::supplied`. That skips the path through `reset_to` (`host.rs:2019-2088`), which checks each row against the entity (`resting`), then calls `hold()` and `publish()` on the stores so the reader sees the loaded world. The story says "opening a PostgreSQL host does no work per stored row" is inferred (`loaded-runner-writer-verdict-flake.md:249`). Its acceptance checks only time and counts of commands (`:172-190`). A reader that saw 0 loans would make reads cost nothing and pass every measurement. The mutant check covers only `reading_a_small_view_does_not_make_the_writer_pay` (`:183-190`). The loaded case is expressly not required to fail the mutant (`:189`), and it uses its own builder `loaded`. The helper's new measurement needs an acceptance line that the reader counts `SMALL_VIEW_HELD` loans before the first block, using `loans(&reader)` (`adversary_concurrent_reads.rs:100`). That line is shared by both PostgreSQL cases, so the loaded case cannot pass on an empty store.

Out of my lane:
- Parallel safety: D4 edits `CHANGELOG.md` under `## [Unreleased]`, and U1 also edits `CHANGELOG.md` in that section (`CHANGELOG.md:7-36`). The body's "Would collide with" (`:251`) names only the two test files.
- Acceptance: the claim that the base fails at 19 ms (`:194`) rests on round-trip times the story itself calls inferred. It has no fallback if the base passes at 19 ms.

```findings
[{"file": ".engineering/planning/story/loaded-runner-writer-verdict-flake.md", "line": 172, "category": "design", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "D1 A writes the loans into the bare store before the host opens, bypassing reset_to's row check and reader publish (host.rs:2019-2088). No acceptance line checks that the reader counts SMALL_VIEW_HELD loans before the first block, and the loaded case is exempt from the mutant check (:189). A reader seeing 0 loans would make the measure pass vacuously. Add to the shared measurement a check that loans(&reader) equals held, and state that the check ran on both PostgreSQL cases."}]
```
