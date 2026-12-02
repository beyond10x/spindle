---
format: aep.planning-md/3
id: review-result:wave60-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 60
relations:
- reviews: story:request-span-tree
revision: 1
---
needs-revision

Two findings, both in the acceptance of `story:request-span-tree`; every other case reads as observable and checkable.

story:request-span-tree — the 404 guard's transition sentence contradicts the tree: "red before only for the id the guard has no route for, so named a guard". At ff2b35a4 `Reserved::of` sends every unmatched `/__spindle/` path to `Reserved::Other`, and `reserved` answers `Other` with `not_found()` (`crates/spindle-ingress/src/observe.rs:146-156`, `:1448-1453`). `--observe` alone therefore already answers 404 for any trace id, so the case is red for no id. The body should say "Guard: holds before the change" as `without_traces_no_trace_id` does. It should also say what a `POST` to the trace route answers without the flag, since the case checks only the status for "any id", not the method. — .engineering/planning/story/request-span-tree.md:277-279

story:request-span-tree — `each_span_is_one_sample_of_its_family` claims to hold "that no store call outside a command makes a span", but a count-equality check cannot show that. If a store call outside a command landed a sample in the `OpenMatch` request, the counts would differ and the case would fail. If none lands, the case shows only that this request has none. The no-span-outside-a-command behaviour is observed only by `spans::a_store_sample_lands_under_the_open_command` (line 298-300). The body should drop that clause from this case, or name a request that makes a store call outside a command and check that no span appears for it. — .engineering/planning/story/request-span-tree.md:248-253

Read: `story:request-span-tree`, 1 of 1, the whole body, read from the scratch draft as the brief directs rather than `aep plan artifact show`, plus the acceptance critic rubric. Checked in the tree at ff2b35a4:
- `problems` at `trace_nouns.rs:220` and the `adversary_w59_u1.rs:13` import.
- The `validator` helper near `trace_nouns.rs:52`, `serve` at `observe.rs:84` and `mod trace_nouns;` at `main.rs:152`.
- The `served-review` and `adversary-served-cascade-retry` fixtures, and `system.yaml`'s `on_failure: retry`.
- The Taskfile checks the acceptance names.
- The `test.workspace.tests` baseline of 2,919.
- The `Reserved` routing in `observe.rs`.

Could not establish:
- That rally's `MatchState` route template exists, and that the retry fixture's request makes the bound command refuse. The body itself marks both as inferred.
- The runtime figures (109,581 allocations, 87 commands), the `ess` 0.99.2 scratch measurements, and wave 59's closure on main. I did not recompute any of them.
- Whether `at` is millisecond-precision. `the_root_fits_the_request` (line 262-263) divides `start_us` by 1,000 and compares it to the record's `at`, which the observe API serves as a timestamp string. I assumed millisecond precision.

Out of my lane: D1 putting a `host.rs` edit in this story's hunks beside `story:loaded-runner-writer-verdict-flake` (design and parallel-safety), and the per-case compound assertions, which I judged as one test case each.

```findings
[
  {
    "file": ".engineering/planning/story/request-span-tree.md",
    "line": 277,
    "category": "acceptance",
    "severity": "warning",
    "verdict": "needs-revision",
    "origin": "introduced",
    "message": "without_traces_the_route_answers_404 says it is 'red before only for the id the guard has no route for', but at ff2b35a4 every unmatched /__spindle/ path already answers 404 (observe.rs:146-156 Reserved::Other, :1448-1453 not_found()), so the case is red for no id; state it as a plain guard that holds before the change and say what POST answers without the flag."
  },
  {
    "file": ".engineering/planning/story/request-span-tree.md",
    "line": 248,
    "category": "acceptance",
    "severity": "warning",
    "verdict": "needs-revision",
    "origin": "introduced",
    "message": "each_span_is_one_sample_of_its_family claims to hold 'that no store call outside a command makes a span', but count equality cannot show it (such a call would break the equality, not pass it); drop the clause here or add a request that makes a store call outside a command and asserts no span for it."
  }
]
```
