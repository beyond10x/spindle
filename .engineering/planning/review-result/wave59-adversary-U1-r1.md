---
format: aep.planning-md/3
id: review-result:wave59-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 59 U1
relations:
- reviews: story:trace-nouns-specified
revision: 1
---
unit: wave 59 U1, story:trace-nouns-specified; findings cover 473f3f493e (cases committed as c7a99f11c8 on adv/w59-nouns)
verdict: NEEDS-CHANGE
cases: executed 50→58 (Rust, modules trace_nouns + observe + adversary_w59_u1), red 5; vitest 2 added, both green
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 6 paths
needs-coordinator: none

commit: c7a99f11c885a4b051ae10f2935f09ab2f0ff7b4

## 1. Diff

```
 .../tests/spindle-cli/adversary_w59_u1.rs          | 246 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 ui/src/api/adversary_w59_u1.test.ts                |  70 ++++++
 3 files changed, 317 insertions(+)
```

Test files only. The `main.rs` change is one `mod adversary_w59_u1;` line. No implementation file touched.

## 2. Cases

`crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs`, against 473f3f493e:

| case | result | what it shows |
|---|---|---|
| `an_unrouted_span_naming_no_component_of_the_model_is_r19` | red | An ingress span with no `kind` and `component: "rally-player-north"` gives no line. R19 applies wherever R16 holds and the span is not a console span. |
| `an_unrouted_span_carrying_an_identity_is_r18` | red | An ingress span with no `kind` and `name: "m1"` (an entity identity) gives no line. D6 says an unrouted span has none of the four labels; R18 says `name` must be declared as its `kind` says. |
| `an_ingress_span_under_a_span_not_held_is_also_r10` | red | When S1's `parent_span_id` is `a0000000000000ff`, the checker gives R7 and R9 but not R10. R10 says every `parent_span_id` names a span of the list. |
| `a_duplicated_parent_id_is_r5_alone` | red | When S3 takes S2's id, the checker gives R5 plus five R9 lines and two R12 lines. Spans that sit where D8 puts them are blamed, because the parent resolves to the span listed last. |
| `the_schema_holds_the_length_its_summary_promises` | red | The `TraceId` and `SpanId` summaries say "The schema holds the length", but the generated `Trace` schema accepts ids of 31 and 15 digits. |
| `an_unrouted_request_keeps_the_rules` | green | Guard: S1 alone, without the four labels, gives no line. |
| `a_record_without_trace_id_reads_as_before` | green | Every `requests/*.json` without `trace_id` validates against the new `RequestLog` schema and reads as the new type. Writing the type back adds no `trace_id`. A `null` `trace_id` is refused by both the schema and the type. |
| `valid_edges_of_nesting_are_kept` | green | No false positives on: S8 ending exactly when S1 ends; S3 starting with S2 and listed after it; S6 starting with S2. A child listed before its parent at the same start gives R8 alone. |

`ui/src/api/adversary_w59_u1.test.ts`, both green:
- `requestLogShape` accepts `traced.json` with and without `trace_id`, and refuses a `null` one.
- `traceShape` refuses six cases: a missing `result`, an undeclared key, `kind` `queue`, `access` `write`, format `spindle-trace/2`, and `start_us` as text. Each gives exactly one expected line.

Red output from the first run of these cases alone (`cargo nextest run --locked -p spindle-cli --test spindle-cli --no-fail-fast -E 'test(/adversary_w59_u1/)'`), verbatim:

```
    thread 'adversary_w59_u1::adversary_w59_u1_the_schema_holds_the_length_its_summary_promises' (476516) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs:159:5:
    [
        "TraceId: the summary says \"The schema holds the length\", and spindle.observe.Trace.schema.json accepts \"4bf92f3577b34da6a3ce929d0e0e473\" (31 bytes) at /trace_id",
        "SpanId: the summary says \"The schema holds the length\", and spindle.observe.Trace.schema.json accepts \"a00000000000003\" (15 bytes) at /spans/2/span_id",
    ]
    thread 'adversary_w59_u1::adversary_w59_u1_an_unrouted_span_naming_no_component_of_the_model_is_r19' (476521) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs:90:5:
    assertion `left == right` failed: []
      left: []
     right: ["R19"]
    thread 'adversary_w59_u1::adversary_w59_u1_an_unrouted_span_carrying_an_identity_is_r18' (476522) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs:102:5:
    assertion `left == right` failed: []
      left: []
     right: ["R18"]
    thread 'adversary_w59_u1::adversary_w59_u1_a_duplicated_parent_id_is_r5_alone' (476523) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs:127:5:
    assertion `left == right` failed: ["R5 span a000000000000002: another span has its span_id", "R9 span a000000000000002: a store span under a store span", "R9 span a000000000000004: a store span under a store span", "R9 span a000000000000005: a store span under a store span", "R9 span a000000000000006: a binding span under a store span", "R9 span a000000000000008: a binding span under a store span", "R12 span a000000000000004 does not lie within its parent a000000000000002", "R12 span a000000000000005 does not lie within its parent a000000000000002"]
      left: ["R5", "R9", "R9", "R9", "R9", "R9", "R12", "R12"]
     right: ["R5"]
    thread 'adversary_w59_u1::adversary_w59_u1_an_ingress_span_under_a_span_not_held_is_also_r10' (476517) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w59_u1.rs:114:5:
    assertion `left == right` failed: ["R7 0 spans have no parent_span_id, not exactly one", "R9 span a000000000000001: an ingress span has a parent"]
      left: ["R7", "R9"]
     right: ["R7", "R9", "R10"]
     Summary [   0.039s] 8 tests run: 3 passed, 5 failed, 1126 skipped
exit 100
```

(The line numbers above come from the run before the cases were formatted. In the committed file the cases start at lines 85, 97, 109, 122 and 134.)

Summed time of the new cases: Rust 0.29 s over 8 cases (slowest 0.076 s); vitest file 64 ms. No case is over 5 s.

## 3. Suite run, after the cases existed

`cargo nextest run --locked -p spindle-cli --test spindle-cli --no-fail-fast -E 'test(/^(trace_nouns|observe|adversary_w59_u1)::/)'`

```
    Starting 58 tests across 1 binary (1076 tests skipped)
        FAIL [   0.011s] ( 1/58) spindle-cli::spindle-cli adversary_w59_u1::adversary_w59_u1_the_schema_holds_the_length_its_summary_promises
        FAIL [   0.021s] ( 3/58) spindle-cli::spindle-cli adversary_w59_u1::adversary_w59_u1_an_unrouted_span_carrying_an_identity_is_r18
        FAIL [   0.023s] ( 4/58) spindle-cli::spindle-cli adversary_w59_u1::adversary_w59_u1_a_duplicated_parent_id_is_r5_alone
        FAIL [   0.025s] ( 5/58) spindle-cli::spindle-cli adversary_w59_u1::adversary_w59_u1_an_unrouted_span_naming_no_component_of_the_model_is_r19
        FAIL [   0.076s] (16/58) spindle-cli::spindle-cli adversary_w59_u1::adversary_w59_u1_an_ingress_span_under_a_span_not_held_is_also_r10
     Summary [   1.372s] 58 tests run: 53 passed, 5 failed, 1076 skipped
exit 100
```

Before count, from the same filter without `adversary_w59_u1` (run after the cases existed): `50 tests run: 50 passed, 1084 skipped`, exit 0.

Other checks:
- `cargo clippy --locked -p spindle-cli --test spindle-cli -- -D warnings`: exit 0.
- `cargo fmt --check -p spindle-cli`: ok.
- `slot pnpm exec vitest run --maxWorkers=2 src/api/adversary_w59_u1.test.ts src/api/types.test.ts`: 2 files, 16 tests passed.
- `slot pnpm typecheck`: no errors.

The whole workspace was not run.

## 4. Findings

All four cover 473f3f493e. What reaches them: no run writes a trace yet. `story:request-span-tree` runs `problems` on the trees its run answers, and D6 has it write unrouted ingress spans.

1. **`crates/spindle-cli/tests/spindle-cli/trace_nouns.rs:441`**: NEEDS-CHANGE, introduced, warning.
   - The defect: `let Some(kind) = kind else { continue; }` skips R18 to R21 on every span without `kind`. The story limits that skip to spans where R16 fails and to `console` spans.
   - Effect: an unrouted ingress span can carry a component the model lacks, or an identity or path value in `name`, and gets no line.
   - Fix: for a span without `kind`, check R19 on `component`. Give R18 (or R20 widened to unrouted spans) when `name` or `domain` is present.
2. **`crates/spindle-cli/tests/spindle-cli/trace_nouns.rs:325`**: CONFIRMED, introduced, note.
   - The defect: an ingress span with a parent gets R9, but that parent is never checked against R10.
   - Effect: a parent no span holds gives R7 and R9 without R10.
   - Fix: look up the parent of an ingress span too.
3. **`crates/spindle-cli/tests/spindle-cli/trace_nouns.rs:278`**: CONFIRMED, introduced, note.
   - The defect: `held` maps a duplicated id to the span listed last.
   - Effect: a duplicated parent id gives R9 and R12 lines against spans that keep D8, alongside the R5 line.
   - Fix: resolve a parent among every span holding the id, or skip R9, R12 and R13 for children of an id that R5 names.
4. **`ess/domains/observe.yaml:582`** (and the `SpanId` summary just below it): NEEDS-CHANGE, introduced, warning.
   - The defect: the summaries say "The schema holds the length". They are generated into `spindle.observe.TraceId`, `SpanId` and `Trace.schema.json`. Those schemas carry only `x-ess-invariants`, with no `minLength` or `maxLength`, so they accept 31- and 15-digit ids.
   - The story's own measurement and the mutant table's schema assertion say the same.
   - Fix: reword the summaries (the length is stated, and `problems` R1 and R3 hold it), then `task generate:observe`.

## 5. Attacked, not broken

- R6 is checked first: an empty list gives R6 alone, as the story says.
- R1/R2 and R3/R4: uppercase, `g` and short ids give R1 or R3. All-zero ids give R2 or R4. Ids with non-ASCII characters are rejected byte-wise.
- R8: adjacent windows and the same-start tie; cycles among command and binding spans always trip R8.
- R11 is checked only with exactly one root. A second root is already R7; the story's mutants do not depend on this.
- R12/R13: a binding span starting with its parent or ending after it is kept; a binding span ending exactly with the root is kept.
- R16 to R21 on the 27 mutants; the external case on served-review.
- `RequestRecord` without `trace_id`, under the new schema and type: reads as before, and nothing is written back. A `null` is refused.
- The generated Rust and TypeScript types match the domain field for field, with the optional fields and enums. `MetricLabelKind` is exported.
- `traceShape` refuses what the schema refuses.
- `traced.json` agrees with the trace on id, operation, duration and rally's OpenMatch route. The fixture's binding spans match rally's `west-watches` and `east-watches` on `BallMoved`.
- `the_documents_say_traces_are_specified` checks exactly what Acceptance lists. The § 9 text does say "in scope and opt-in". No document hole found.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path> (this report)

Inside the worktree and untracked: `ui/node_modules`, from `pnpm install --frozen-lockfile --offline` (it is ignored by git). I ran no worktree lease command.

## 7. Findings block

```findings
[
  {"file": "crates/spindle-cli/tests/spindle-cli/trace_nouns.rs", "line": 441, "category": "contract-drift", "severity": "warning", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "A span without kind skips R18-R21, so an unrouted ingress span naming a component the model lacks (R19) or carrying an entity identity as name (R18) gives no line, against the story's rule scope and D6."},
  {"file": "crates/spindle-cli/tests/spindle-cli/trace_nouns.rs", "line": 325, "category": "contract-drift", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "An ingress span's parent_span_id is never checked against R10, so a parent no span holds gives R7 and R9 without R10."},
  {"file": "crates/spindle-cli/tests/spindle-cli/trace_nouns.rs", "line": 278, "category": "boundary", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "A duplicated span id resolves to the span listed last, so a duplicated parent id gives five R9 and two R12 lines against correctly placed spans beside the R5 line."},
  {"file": "ess/domains/observe.yaml", "line": 582, "category": "contract-drift", "severity": "warning", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "The TraceId and SpanId summaries, generated into the JSON Schema, say the schema holds the length, while that schema accepts 31- and 15-digit ids."}
]
```
