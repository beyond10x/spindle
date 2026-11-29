---
format: aep.planning-md/3
id: review-result:wave40-adversary-U5-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 40 U5
relations:
- reviews: story:request-histogram-operation-labels
revision: 1
---
unit: wave 40 U5 story:request-histogram-operation-labels, commit f4ba7b44b (adv/w40-u5, base 7e738665e)
verdict: nothing found (2 doc notes, CONFIRMED, severity note)
cases: executed 288→290, red 0 (the 2 probes were green, run alone and in the suite, then removed; not committed)
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 4 paths (scratch, listed in part 6)
needs-coordinator: none

## 1. git --no-pager diff --stat

Empty. The worktree is clean at f4ba7b44b; no commit was made. During the probe, the diff touched only
`crates/spindle-ingress/tests/spindle-ingress/main.rs` (+1 line) and the new
`crates/spindle-ingress/tests/spindle-ingress/adversary_w40_u5.rs`. Both are test files. Both
were removed after the probes passed.

## 2. Cases written (probes), run alone

File: `crates/spindle-ingress/tests/spindle-ingress/adversary_w40_u5.rs`. A copy is kept at
`<scratch>/u5/adversary_w40_u5.rs.green`. The desk fixture runs with the console, and the listener
uses `bind_reading`. Five requests are sent: a view read (200), `OpenDesk` announcing a body of
`BODY_LIMIT + 1` (413, refused before the operation), `DELETE` on the view path (405), `/no/such/route`
(404) and `GET /api/model` (console). Then the exposition is read.

- `adversary_the_histogram_names_what_the_counter_names_for_every_answer`: keyed by
  (method, route, kind), the histogram has the same series as `spindle_http_requests_total` with the
  same counts. For a command or view, `name` equals the counter's `operation`, and `name` is
  `domain + "." + local` with no dot in `local`. For a console or unrouted request, `domain` and
  `name` are empty. It also checks exact lines for the 413 (`domain="study.desk",kind="command",name="study.desk.OpenDesk"`),
  the 405 and 404 (all empty) and the console request (`kind="console"`).
- `adversary_an_aggregated_histogram_keeps_method_and_kind_only`: under `SeriesMode::Aggregated`,
  `route`, `domain` and `name` are empty, there is one series per (method, kind), and the set is
  {DELETE/"", GET/"", GET/console, GET/view, <open method>/command}, each with count 1.

Run alone, verbatim:
```
    Starting 2 tests across 1 binary (264 tests skipped)
        PASS [   0.011s] (1/2) spindle-ingress::spindle-ingress adversary_w40_u5::adversary_the_histogram_names_what_the_counter_names_for_every_answer
        PASS [   0.014s] (2/2) spindle-ingress::spindle-ingress adversary_w40_u5::adversary_an_aggregated_histogram_keeps_method_and_kind_only
     Summary [   0.015s] 2 tests run: 2 passed, 264 skipped
exit 0
```
Both are green. They show no defect, so they are not findings and were not committed.

## 3. Suite run (after the probes existed)

`cargo nextest run -p spindle-ingress` (cargo shim, slot):
```
    Starting 290 tests across 2 binaries
     Summary [  19.509s] 290 tests run: 290 passed, 0 skipped
exit 0
```
Without the 2 probes: 288. The step took 19.5 s, and no test came near 60 s.

## 4. Judgement findings (tree: f4ba7b44b)

| # | file:line | finding | verdict | origin | what reaches it |
|---|---|---|---|---|---|
| 1 | crates/spindle-ingress/src/observe.rs:650 | The `Timing` doc says "a request to the console has its route and kind `console`". The route holds the console's own path (`/api/model`, `/api/reset`), not `console`; see `listener.rs` `noted` and the unit's own test `a_console_request_has_an_empty_name`. | CONFIRMED | introduced | The next reader of the type. No runtime effect. |
| 2 | ess/domains/observe.yaml:605 | The `MetricLabelKind` summary still says that `console` is written by "the `kind` label of `spindle_http_requests_total`". The request histogram now writes `kind="console"` too, so the sentence names one of the two writers. D4 amended the `MetricLabel` sentence but not this one. | CONFIRMED | introduced | The generated schema, `types.rs` and `types.ts` descriptions. Docs only. |

## 5. Attacked and could not break

- Label cardinality: `domain` comes from the IR (`ir.command/view(handle).domain.name()`) and `name` from the route's operation. No client path or method reaches either. 405 and 404 are unrouted with every label empty. Console paths are the fixed `Console` set.
- Requests routed but refused before the operation: 413 on a command route carries that operation's domain, kind and name, the same as the counter's `operation`. Malformed (400), 411 and 408 go through the same `noted(&asked, …)`. Auth refusals and guard refusals are not counted, or are unrouted.
- Dotted domains: on desk, `name` = `domain + "." + local` with no dot in `local`. The domain is read from the spec and not split from the name (D2 A).
- Parity: the `FAMILIES` labels and summary equal families.json, which still lists 21 families. `the_model_counts_the_families_it_specifies` reads 21. The website, design doc and CHANGELOG agree with the exposition.
- The console UI and other readers of the old 2-label key: none outside tests and docs. `git grep` finds no reader in `ui/src` or in any crate's `src`.
- Aggregated mode: `kind` is kept; `route`, `domain` and `name` are empty; the counts add up.
- Mutants on the unit's tests: the domain filled from the component, a console `name` copying `operation`, and dropping `kind` are each caught by a literal in the unit's tests.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path> (this report)

## 7. Findings

```findings
- file: crates/spindle-ingress/src/observe.rs
  line: 650
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the Timing doc says a console request has its route `console`, but the route holds the console's own path
- file: ess/domains/observe.yaml
  line: 605
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the MetricLabelKind summary names only spindle_http_requests_total as writing kind `console`, but the request histogram now writes it too
```
