---
format: aep.planning-md/3
id: review-result:wave35-adversary-U2-r2
kind: review-result
status: active
title: Adversary, round 2, on wave 35 U2
relations:
- reviews: story:observe-label-vocabulary
revision: 1
---
```
unit: story:observe-label-vocabulary, findings cover 227668746 (cases committed as 3919badff)
verdict: CONFIRMED
cases: executed 264→267, red 2
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 9 paths (part 6)
needs-coordinator: whether the exception list in R2-1 is meant to be complete, or should say "for example"
```

Both new findings are in wording that commit 22766874 added. Neither changes what the code does. Each is a red test because the model's text now contradicts itself. F1 from round 1 is fixed: its case is now green.

**1. Diff.** `git --no-pager diff --stat 227668746..HEAD` shows one file, a test:
```
 .../tests/spindle-ingress/adversary_w35_u2.rs      | 105 +++++++++++++++++++++
```

**2. Cases added** to `crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs`. Each was run alone before the suite.

- **R2-1 `the_rules_exception_names_every_label_whose_values_spindle_defines` (line 343), red.**
  - The model's rule says no label value is anything the model does not declare. Its exception then names four labels whose values Spindle defines.
  - The 18 families carry 11 such labels. The other seven break the rule as written and are not in the exception.
  ```
  left: ["class", "failure", "method", "status_class"]
  right: ["carried", "class", "counted", "failure", "method", "mode", "refusal", "retried", "source", "status_class", "timed"]
  test result: FAILED. 0 passed; 1 failed; ... 242 filtered out; finished in 0.00s
  ```
- **R2-2 `every_metric_label_kind_says_what_name_holds_for_it` (line 376), red.**
  - `console` is now a `MetricLabelKind`, but the vocabulary's `name` clause still lists only the six model constructs.
  - So a family labelled `kind="console"` has no specified `name` value, and any value it writes breaks the rule.
  ```
  the `name` clause "the qualified name of an entity, command, view, event, external cause or binding (a binding by its binding id)" says nothing of what `name` holds for kind ["console"]
  ```
- **`every_operation_kind_is_a_metric_label_kind`, green, kept.**
  - The model has two separate enums: `OperationKind` (the request record's `kind`, which the HTTP label writes) and `MetricLabelKind`.
  - This test fails if someone adds a value to `OperationKind` and not to `MetricLabelKind`, which would bring back round 1's F1.

All three run in under 0.01 s.

**3. Suite**, run after the cases existed:
- `cargo test --locked -p spindle-ingress --no-fail-fast`: exit 101, 18 s wall.
  - lib: `ok. 24 passed`
  - `tests/spindle-ingress/main.rs`: `FAILED. 241 passed; 2 failed`, the two failures being R2-1 and R2-2.
- `cargo fmt -p spindle-ingress --check`: 0. `cargo clippy --locked -p spindle-ingress --all-targets -- -D warnings`: 0.
- `slot task check:the_generated_types_have_no_drift`: 0. `check:the_observe_domain_validates`: 0 (`spindle v1 — 7 file(s), 4 scenario(s), valid`). `check:every_fixture_answer_validates_against_its_schema`: 0.

**4. Findings**

| # | file:line | verdict | origin | what reaches it |
|---|---|---|---|---|
| R2-1 | `ess/domains/observe.yaml:589` (same text at `docs/design/observe.md:299`) | CONFIRMED | introduced | Every scrape writes `carried`, `retried`, `timed`, `source`, `refusal`, `counted` and `mode`. A reader of the model's rule is told these values cannot exist. |
| R2-2 | `ess/domains/observe.yaml:583` against `:597` | CONFIRMED | introduced | No current family carries `name`. The eight stories that depend on this one will build families from the vocabulary and will hit this. |

Possible fixes (I did not apply them):
- R2-1: list all 11 labels, or put "for example" before the list.
- R2-2: say what `name` holds for `console`, or say a `console` family carries no `name`.

Judgement only, no test: `MetricLabelKind` repeats `OperationKind`'s three values. The kept green case guards against the two drifting apart.

**5. Attacked, not broken**
- The literal `console` enum in the unit test, and round 1's exposition case: both green.
- Generated types: no drift. The vocabulary is JSON schema only; `types.rs` and `types.ts` changed only their hash lines.
- CHANGELOG and the design doc: their kinds and cardinality wording match the schema.
- The empty `kind` value on an unrouted request: in Prometheus an empty value counts as no label, so I did not raise it.

**6. Written outside the worktree**, all under `<local path>`:
- `r2-red-a.log`
- `r2-red-b.log`
- `r2-green-c.log`
- `r2-suite.log`
- `r2-fmt.log`
- `r2-clippy.log`
- `r2-check:the_generated_types_have_no_drift.log`
- `r2-check:the_observe_domain_validates.log`
- `r2-check:every_fixture_answer_validates_against_its_schema.log`
- `r2-commit-msg.txt`

My worktree lease `adv-w35-u2-r2` is acquired and released.

**7.**
```findings
- file: ess/domains/observe.yaml
  line: 589
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the label rule's exception names method, class, status_class and failure, but the 18 families also write carried, retried, timed, source, refusal, counted and mode with values Spindle defines, so the rule as written is broken by seven unnamed labels
- file: ess/domains/observe.yaml
  line: 583
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: MetricLabelKind gained console, which names nothing of the model, yet the vocabulary's name clause lists only six model constructs, so a family labelled kind=console has no specified name value that satisfies the rule
```
