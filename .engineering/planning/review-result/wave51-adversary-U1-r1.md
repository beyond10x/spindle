---
format: aep.planning-md/3
id: review-result:wave51-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 51 U1
relations:
- reviews: story:view-filter-on-an-omitted-parameter
revision: 1
---
unit: wave 51 U1 of spindle, story:view-filter-on-an-omitted-parameter. Findings cover the unit at 060d9b7dc plus my cases at e100db359 (branch adv/w51-omitted).
verdict: NEEDS-CHANGE
cases: executed 319→330, red 2
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 12 paths (part 6)
needs-coordinator: none

Commit: **e100db359**. Not pushed. I changed no implementation file.

## 1. Diff stat (060d9b7dc..e100db359)

```
 .../fixtures/adversary-w51-u1/domains/desk.yaml    | 139 ++++++
 .../tests/fixtures/adversary-w51-u1/system.yaml    |  19 +
 .../tests/spindle-host/adversary_w51_u1.rs         | 497 +++++++++++++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
 crates/spindle-host/tests/spindle-host/postgres.rs |  33 ++
```
Every path is a test file or a test fixture.

## 2. Cases

All cases are in `crates/spindle-host/tests/spindle-host/adversary_w51_u1.rs`. Each runs on memory and SQLite, and each is compared with ESS's interpreter (`Interpreted`, ESS 0.99.2 as locked, `views.rs` select and `absent_text_operands`). `postgres.rs` runs the same cases on PostgreSQL.

**Red**

1. `a_quantifier_unknown_for_its_row_stays_unsupported`: red. The filter is `{exists: {in: labels, as: label, that: {all: [defined(param.session_id), label == param.session_id]}}}` and the row holds no `labels`. With `session_id` sent, the read is `Unsupported` (green, which shows the row field is the cause). Without `session_id` the case expects `Unsupported`, but the code returns `Parameters`. Output of the run of this case alone:
   ```
   panicked at .../adversary_w51_u1.rs:350:5:
   memory org.desk.GuardedLabels without session_id over a row without labels: unsupported as with it (the parameter is guarded and sending it changes nothing), not Err(Parameters { view: "org.desk.GuardedLabels", detail: "the filter `exists label in labels: ((defined(param.session_id) and label == param.session_id))` compares the parameter session_id, which the read left out, ...; send the parameter session_id, or guard the filter by it: {all: [defined(param.session_id), {exists: ...}]} ... " })
   ```
   The refusal tells the caller to add a guard the filter already has. The assertion is now at line 410.
2. `a_text_parameter_the_interpreter_excuses_is_not_named`: red. The filter is `{any: [{note: {contains: {param: q}}}, session_id == param.session_id]}`. Leaving out `q` alone hides the row (`200 []`, green, the same as the interpreter). With both left out, the refusal names `q` and guards on it:
   ```
   panicked at .../adversary_w51_u1.rs:174:9:
   memory org.desk.SearchOrSession: the refusal names the parameter session_id: the filter `(note contains {param: q} or session_id == param.session_id)` compares the parameters q and session_id, which the read left out, ...; send the parameters q and session_id, or guard the filter by them: {all: [defined(param.q), defined(param.session_id), {any: ...}]} ..., {any: [{not: defined(param.q)}, {not: defined(param.session_id)}, {any: ...}]} every row; ...
   ```
   Line 174 is the check inside `assert_names`; the call site is line 279.

**Green**

These hold on memory, SQLite and PostgreSQL, and agree with the interpreter:
- `{not: a comparison}` is refused as a parameter.
- Nested `all`/`any`/`not`: an undecided row refuses the read, and a row the filter decides answers `[]`.
- `exists` over an omitted `Optional<List>` parameter is refused, naming `sessions`.
- `{not: contains}` without `q` still hides the row.
- With two parameters left out, both are named in the filter's order in both guarded forms. With one of them sent, only the other is named.
- One parameter read on both comparisons is named once.
- A guard on another parameter is not named.
- `a_decided_guard_on_an_omitted_parameter_keeps_a_row_field_unsupported` and `a_guarded_omitted_parameter_beside_an_unguarded_one_is_not_named` pin the D2 narrowing.

The first module run showed two more reds: `a_guard_on_another_parameter_is_not_named` and `a_guarded_omitted_parameter_beside_an_unguarded_one_is_not_named`. These were my own assertion error: the forbidden text `defined(param.other)` also appears inside the quoted filter. I narrowed the assertions to the guard prefix, and both now pass. They were not findings.

**Mutant probe.** In a copy of the tree in scratch, I changed `view.rs:927` to `if false && predicate.evaluate(self) != Truth::Unknown`, which removes the narrowing. The unit's 3 `omitted_parameter::*` cases stayed green. My 2 narrowing cases went red, for example:
```
memory org.desk.NoteAndGuardedOther without other over a row of no note: unsupported, not Err(Parameters { ... compares the parameter other ...
```
The copy and its `target/` are deleted.

## 3. Suite run, after the cases existed

- `cargo nextest run --locked -p spindle-host --test spindle-host --no-fail-fast`: `330 tests run: 328 passed, 2 failed, 19 skipped`, exit 100. The 2 failures are the two red cases above. The "before" count of 319 is this run minus my 11 cases, taken from the same run, not from a second run.
- `slot --timeout 30m --tokens 4 task check:postgres`: `227 tests run: 225 passed, 2 failed`, exit 201. The run took 56.9 s, and no test was over 15 s. The failures are `postgres::adversary_w51_u1_a_quantifier_unknown_for_its_row_stays_unsupported` and `..._a_text_parameter_the_interpreter_excuses_is_not_named`. `postgres::an_omitted_parameter_is_refused_as_a_parameter` (the unit's case) and `postgres::adversary_w51_u1_omitted_parameters_are_named_as_on_memory` passed.
- `cargo clippy -p spindle-host --tests -- -D warnings` and `cargo fmt --check` are clean.
- Every new case runs under 1 s.

## 4. Findings

**F1, `crates/spindle-host/src/view.rs:937`** (`collect_omitted`, the `term =>` arm). NEEDS-CHANGE, introduced, warning.
- **Measured:** case 1, red on all three stores.
- **Cause:** the arm takes every omitted parameter path of an unknown term without checking that the parameter is the cause. A quantifier term (`exists`/`forall`) whose collection is an absent `Optional` row field, and whose body guards or decides the parameter, is answered `400` "send the parameter". Sending it still leaves the read unknown, which is then `501`. This breaks D3, and it breaks the narrowing that the function's own doc promises.
- **What reaches it:** any view whose filter quantifies over an `Optional<List>` field and reads a parameter in the body. Nothing in the repository's fixtures does this yet.
- **Possible fix:** for `Forall`/`Exists`, count an omitted parameter only when the collection is observed (or walk the body per element). Alternatively, count a parameter only if binding it to a value would change the term from unknown.

**F2, `crates/spindle-host/src/view.rs:937`**, together with `absent_text_operands` at `:825`. NEEDS-CHANGE, introduced, warning.
- **Measured:** case 2. The refusal names `q`, a parameter whose absence alone ESS hides rather than refuses.
- **Effect:** the proposed guarded forms (`defined(param.q)`, `{not: defined(param.q)}`) change the answer of a read that sends `session_id` and leaves out `q`. The original filter answers the session's rows for that read; the guarded forms give no rows or every row.
- **What reaches it:** any search view that combines `contains {param: …}` with a compared `Optional` parameter. The `text-filters` fixture already has the `contains` half.
- **Possible fix:** in `collect_omitted`, skip a parameter that only a string operator reads (`filter.reads_text_parameter(name)`, and no comparison reads it).

**F3, `crates/spindle-host/src/view.rs:927`**. CONFIRMED, introduced, note.
- **Measured:** removing the narrowing early return left the unit's suite green (mutant probe in part 2).
- My two narrowing cases now cover this line.

**F4, `crates/spindle-host/src/host.rs:2466`**. CONFIRMED, introduced, note.
- **Measured:** the `Host::view` doc still lists `HostError::Parameters` only "for a view with a required parameter".
- **What reaches it:** `Host::view` (single row by identity) reads with no parameters, so it now answers `Parameters` with "send the parameter session_id". That route has no way to send a parameter.
- I found no ingress route that reaches it; the callers are embedders and CLI play.

**F5, `crates/spindle-host/src/view.rs:1139`**. CONFIRMED, introduced, note (judgement, no test).
- The class of the refusal (`400` or `501`) is decided by the first undecided row the scan meets. In the same view and read, a row that is unknown only through a field and a row that is unknown only through the parameter give different statuses depending on identity order.
- This follows from D5 (the check is per row). It is stated here only so the choice is a visible one.

## 5. Attacked and not broken

- `not` over a comparison.
- Nested any/all/not.
- Membership in an omitted list parameter (`exists in param.sessions`).
- `not contains` keeps hiding the row.
- Two omitted parameters: naming and order.
- One parameter read twice.
- A guard on another parameter, given or omitted.
- A decided guard beside a row field keeps `501`.
- Memory, SQLite and PostgreSQL agree on every case. Filters run in the host, so no store pushes a filter down.
- The conformance mapping (`target.rs:702`) is unchanged.

## 6. Paths written outside the worktree

All are in `<local path>`:
- `red-quantifier.log`
- `red-text.log`
- `module.log`
- `module2.log`
- `suite.log`
- `postgres.log`
- `mutant.log`
- `mutant-run.sh`
- `wait.sh`
- `commit-msg.txt`
- `mutant/` (deleted)
- `mutant/target/` (deleted with the copy)

The worktree's own target is on the build node.

## 7. Findings block

```findings
- file: crates/spindle-host/src/view.rs
  line: 937
  category: acceptance
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a quantifier over a row's absent Optional list whose body guards the parameter is refused 400 "send the parameter" though sending it leaves the read unknown (D3 broken), because collect_omitted takes every omitted parameter path of an unknown term
- file: crates/spindle-host/src/view.rs
  line: 937
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a text parameter whose absence ESS's interpreter excuses (contains) is named beside an omitted compared one, and the proposed guarded forms guard it too, changing the answer of a read that sends only the compared parameter
- file: crates/spindle-host/src/view.rs
  line: 927
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: removing the D2 narrowing early return leaves the unit's suite green; only the adversary's two narrowing cases catch it
- file: crates/spindle-host/src/host.rs
  line: 2466
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Host::view's doc names Parameters only for a required parameter, and its new Parameters refusal tells the caller to send a parameter that a single-row read cannot carry
- file: crates/spindle-host/src/view.rs
  line: 1139
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: whether a read is refused 400 or 501 depends on which undecided row the scan meets first, so one read can change class when a row is added
```
