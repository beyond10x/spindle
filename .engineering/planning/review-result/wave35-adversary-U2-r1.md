---
format: aep.planning-md/3
id: review-result:wave35-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 35 U2
relations:
- reviews: story:observe-label-vocabulary
revision: 1
---
unit: story:observe-label-vocabulary. Findings cover head be5449951 (369e8f727 plus my test commit).
verdict: CONFIRMED
cases: executed 259→264, red 1
origin: introduced 1 / pre-existing 0 / undecided 2
wrote-outside-worktree: 11 paths (part 6)
needs-coordinator: decide whether the `kind` label clash (finding 1) is accepted under D1 A or needs the model text or the vocabulary to change. I took no worktree session lease; the tree was used only for my test commit.

**1. Diff stat** (369e8f727..HEAD). Both paths are test files; no implementation file changed.
```
 .../tests/spindle-ingress/adversary_w35_u2.rs      | 303 +++++++++++++++++++++
 .../spindle-ingress/tests/spindle-ingress/main.rs  |   1 +
 2 files changed, 304 insertions(+)
```

**2. Cases added**
File: `<local path>`. Every case runs in under 1 s.

- `every_kind_label_the_exposition_writes_is_a_metric_label_kind` — **RED.** It serves the fixture `adversary-w27-u7` with the console, sends one `Post` and one `GET /api/model`, then scrapes the metrics. It asserts that every non-empty `kind` value on `spindle_http_requests_total` is a value of `MetricLabelKind`.
  - My first run failed for the wrong reason: the harness expected `GET /api/model` on `listener.next`, but the reader answers it on its own thread. I fixed the harness and ran the case alone again. Its red output:
    ```
    thread 'adversary_w35_u2::every_kind_label_the_exposition_writes_is_a_metric_label_kind' panicked at crates/spindle-ingress/tests/spindle-ingress/adversary_w35_u2.rs:293:5:
    spindle_http_requests_total writes kind values ["console"] that MetricLabelKind ["entity", "command", "view", "event", "external", "binding"] does not have
    test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 239 filtered out; finished in 0.01s
    ```
    After `cargo fmt` the assertion moved to line 298.
- `the_families_fixture_validates_against_the_generated_schema` — green. Validates the fixture against `MetricFamilies.schema.json` with the `jsonschema` crate, in the default test step, and checks there are 18 families.
- `the_schema_refuses_a_family_without_a_specified_level_and_unit` — green. The schema refuses a family with no `level`, no `unit`, `level` set to `seed` or `observe`, or `unit` set to `count`, `null` or `""`. It kills a mutant that makes either field optional.
- `the_decided_levels_and_units_are_the_fixtures` — green. Pins as literals the levels and units that D3, D5 and the coordinator decided. It kills a mutant that changes the fixture and `FAMILIES` the same way, which the unit's own equality test cannot catch.
- `a_unit_the_name_carries_is_the_families_unit` — green. Property: a family name contains `seconds`, `bytes`, `rows`, `ticks` or `requests` as a word exactly when its `unit` is that value.

**3. Suite run** (after the cases existed)
- `cargo test --locked -p spindle-ingress --no-fail-fast`: unit tests 24 passed; integration `FAILED. 239 passed; 1 failed`; exit 101. The one failure is the red case above.
- The same run with `-- --skip adversary_w35_u2` (my 5 cases left out): 24 + 235 passed, exit 0. That gives the "before" count of 259.
- `cargo clippy --locked -p spindle-ingress --all-targets -- -D warnings`: exit 0. `cargo fmt -p spindle-ingress --check`: exit 0.
- `slot task check:the_observe_domain_validates check:every_fixture_answer_validates_against_its_schema check:the_generated_types_have_no_drift`: exit 0. The spec is valid (`7 file(s), 4 scenario(s), valid`), the families fixture validates (`1 instance(s), 1 valid, root spindle.observe.MetricFamilies.document`), and the generated types have no drift.

**4. Findings**
- **F1** at `ess/domains/observe.yaml:577` (CONFIRMED, introduced, warning). The new vocabulary declares a `kind` label whose values are `MetricLabelKind`. The existing `spindle_http_requests_total` already exposes a `kind` label, and it writes `console` for every console request. So one exposition now has one label name with two different sets of values.
  - The story's Scope says that label holds only `command` or `view`, "both values of the vocabulary's kind". That is false; the same wrong claim is in the `KEPT_LABELS` comment at `metrics.rs:765`.
  - What reaches it: any console request on an observed run (for example `POST /api/reset`). The spindle-cli test `a_reset_leaves_counters_and_the_log_intact` already asserts `kind="console"`.
  - D1 A keeps the old labels. Options are to say the clash explicitly in the `MetricLabel` text, or to add `console` to `MetricLabelKind`. Which one is the coordinator's call.
- **F2** at `metrics.rs:270` (INFEASIBLE, undecided, note). The vocabulary's `domain` and `name` labels take their values from the specification, but they are in neither `SPECIFIED_LABELS` nor `KEPT_LABELS`. So `--observe-series aggregated` would not write them empty. No family uses them yet; the first story that builds one has to settle this. The case can't be written now: no family uses them, and `FAMILIES` is `pub(crate)`.
- **F3** at `docs/design/observe.md:295` and `observe.yaml:585` (INFEASIBLE, undecided, note).
  - The text says "so every family's cardinality is bounded by the specification". Taken literally, that is false for the 18 existing families: `method`, `class`, `status_class`, `failure` and similar labels take values Spindle defines, not the model.
  - "Built from now on" is also an undated phrase in a contract that will be read long after this change.

**5. Attacked, not broken**
- Fixture, `FAMILIES` and schemas agree on every level and unit.
- `level` and `unit` are required, and only specified values pass.
- D3, D5 and the coordinator's levels are as decided.
- Units match the family names.
- The acceptance test reads the generated schema, not `SPECIFIED_LABELS`.
- The UI shape types `level` and `unit` with `oneOf` against the generated enums.
- The CHANGELOG entry is under `[Unreleased]` / `### Added`.

**6. Paths written outside the worktree**, all under `<local path>`:
`commit-msg.txt`, `red-alone.log`, `red-alone-2.log`, `module.log`, `module2.log`, `suite.log`, `suite-before.log`, `fmt.log`, `fmt2.log`, `clippy.log`, `tasks.log`.

```findings
- file: ess/domains/observe.yaml
  line: 577
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the vocabulary's kind label (MetricLabelKind) clashes with the exposed kind label of spindle_http_requests_total, which writes console, a value MetricLabelKind lacks (red case adversary_w35_u2::every_kind_label_the_exposition_writes_is_a_metric_label_kind)
- file: crates/spindle-ingress/src/observe/metrics.rs
  line: 270
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: undecided
  message: the vocabulary's domain and name labels take specification values but are in neither SPECIFIED_LABELS nor KEPT_LABELS, so the aggregated series mode would not write them empty once a family carries them
- file: docs/design/observe.md
  line: 295
  category: judgement
  severity: note
  verdict: INFEASIBLE
  origin: undecided
  message: the rule claims every family's cardinality is bounded by the specification, which the 18 existing families with Spindle-defined label values (method, class, status_class, failure) do not meet, and "built from now on" is an undated phrase in a contract
```
