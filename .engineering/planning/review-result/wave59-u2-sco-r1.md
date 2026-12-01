---
format: aep.planning-md/3
id: review-result:wave59-u2-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 59 U2
relations:
- reviews: story:loaded-runner-writer-verdict-flake
revision: 1
---
approve

The story claims only what the operator rule promises, and it claims each promise once. I made no store writes.

**Promises extracted from the parent.** The store draft, the operator rule in the brief (`.cache/.../w59/critics-brief-u2.txt:3`) and the revised body give 7 promises. I traced all 7 to an outcome or acceptance line in the body:
1. The case's verdict stops depending on runner load. Outcome and D1 A, `.engineering/planning/story/loaded-runner-writer-verdict-flake.md:13-19`, `:115-125`.
2. The fix is to the measure, not a re-run, a raised timeout, more shards or a longer wait. `:26-30`, `:74-75`, `:130`, `:207-208`.
3. A writer that pays still fails. `:183-190`.
4. The comparison, `LOADED`, `MIN_COMMANDS`, `BLOCK`, `BLOCKS` and `joins` are unchanged, and the change is test-only. `:21-22`, `:209-217`.
5. The draft's "case stays under 60 s" bound is kept. `:168`, `:176`.
6. The failure is reproduced on the base and not only fixed. `:177-179`, `:191-196`.
7. The draft's "20 CI runs" acceptance is replaced by a local check. `:107-110`, `:207`.

**Gap.** None. The draft's own scope was `small_view_not_paid_for`, `SMALL_VIEW_WITHIN` and the loaded case. The body covers all three at `:224-241`, and it also covers the guard case that shares the helper.

**Reach beyond the parent.** Three additions, each traceable to the rule and none a reach:
- The `2 * LOADED` second measurement in D2 A (`:136-147`) is test-only, adds no test and leaves the KPI baseline alone (`:141-142`). It is the local proof that replaces the "20 CI runs" acceptance, which the rule rules out.
- The `CHANGELOG.md` entry in D4 A (`:155-164`) is a product-visible addition, but it is a named decision with the precedent cited, and a Fixed entry under Unreleased is standard here. At 3f2f1d45, Unreleased holds only `### Added` (`CHANGELOG.md:7-37`), so "a new `### Fixed`" is accurate.
- The exclusions at `:254-263` name the product crates, the lane bounds, the memory store and `Taskfile.yml`, and the scope at `:224-250` does not touch any of them.

**Two items claiming one outcome, or a promise narrowed.** Neither applies. The story has a single outcome. The related stories (`story:small-view-writer-test-within-lane-bound`, `story:postgres-lane-margin`, `story:postgres-lane-margin-ci`) are implemented, and the body states what it keeps from each (`:93-110`). The "other lane cases that share a deadline with a setup of their own" are excluded and named (`:262-263`).

**Verified against the tree.**
- `world` and `small_view_not_paid_for` sit at the cited lines, as do `host`, `host_on`, `loaded`, `SMALL_VIEW_HELD`, `SMALL_VIEW_WITHIN` and the loaded case.
- `reset_to` writes `Change` with `expected: None` and empty events, as `:117-119` says.
- `commit_all` exists on the stores, and `Taskfile.yml:284-285` carries the 100 s and 15 s bounds.

**Out of my lane.** Whether `commit_all` on the bare `PostgresStore` is genuinely one transaction, and whether the 40 ms break-even holds, belong to the design critic. Whether each acceptance line is checkable belongs to the acceptance critic. The shared `CHANGELOG.md` with U1 is moot because U1 is already merged. Neither set my verdict.

```findings
[]
```
