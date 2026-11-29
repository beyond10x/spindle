---
format: aep.planning-md/3
id: review-result:wave39-adversary-U4-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 39 U4
relations:
- reviews: story:store-and-kernel-durations
revision: 1
---
```
unit: story:store-and-kernel-durations; head 77a86c55c plus 9608836f3 (branch adv/w39-u4)
verdict: NEEDS-CHANGE
cases: executed 319→323, red 2
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: <local path> (logs, commit message), <local path>
needs-coordinator: none
```

## 1. Diff stat (77a86c55c..9608836f3), test files only

```
 .../tests/spindle-host/adversary_w39_u4.rs         | 252 +++++++++++++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
 .../tests/spindle-telemetry/adversary_w39_u4.rs    |  37 +++
 .../tests/spindle-telemetry/main.rs                |   1 +
 4 files changed, 292 insertions(+)
```

## 2. Cases added (each run alone before the suite)

`crates/spindle-host/tests/spindle-host/adversary_w39_u4.rs`

- `a_failed_write_is_left_out_of_the_decision`: RED. A supplied store sleeps 50 ms in `commit`
  and returns `StoreError::Backend`. The case asserts that the decision `_sum` is under 25 ms.
  Captured:
  `adversary_w39_u4.rs:112:5: the decision holds the 50 ms the store took over the write it refused: HistogramValue { name: "command.desk.notebooks.OpenNotebook.decision.duration_us", ..., counts: [0,0,0,0,0,0,0,0,0,0,1,0,0], sum_us: 50375 }`
- `a_reset_of_supplied_stores_reports_nothing_uncatalogued`: RED. The case uses rally with 3
  supplied `MemoryStore`s and runs OpenMatch and then `reset()`. It asserts that
  `uncatalogued() == 0` on each component. The value is 0 before the reset. Captured:
  `adversary_w39_u4.rs:165:5: a reset reported records no catalogue holds: [("rally-table", 2), ("rally-player-west", 2), ("rally-player-east", 2)]`
- `a_read_of_another_components_store_is_left_out_of_the_decision`: GREEN. On the
  cross-component-reads fixture, the catalogue store sleeps 30 ms on each load or scan.
  IssueGrant reads through `Routed`. The case asserts that the read was counted on the catalogue
  component and that the decision of grants is under 15 ms.

`crates/spindle-telemetry/tests/spindle-telemetry/adversary_w39_u4.rs`

- `the_decision_and_store_keys_carry_the_qualified_domain`: GREEN. It asserts the literal
  `domain: "rally.table"` on `Key::Decision` and on `Key::Stored`. No test of the unit asserts a
  literal domain: its tests read the expected value back from the catalogue.

## 3. Suite (after the cases existed)

- `cargo nextest run -p spindle-host -p spindle-telemetry`: 323 tests ran, 321 passed and 2
  failed (the two red cases above). 14 skipped. Took 10.4 s. Exit 100.
- The same run with `-E 'not test(adversary_w39_u4)'`: 319 tests ran, 319 passed, 18 skipped.
  Exit 0. This run gives the `before` count. It leaves out both new adversary files.

## 4. Findings (tree 9608836f3)

F1 NEEDS-CHANGE / introduced / blocker: a refused write's store time is counted as decision time.
- What was measured: `adversary_w39_u4.rs:112`. The decision `_sum` was 50,375 µs, against 50 ms
  of store time.
- Cause: in `crates/spindle-telemetry/src/kernel.rs:111` (and `:121`, `:141` and `:169`),
  `?` returns before `timed`. A failed write therefore adds nothing to `Counters::stored`, and
  `crates/spindle-host/src/host.rs:2623` does not subtract it.
- What reaches it: a store that fails a commit after the round trip. Examples: PostgreSQL
  serialization or busy errors, a SQLite write error, an `Unknown` commit, a conflict on a moved
  scan. A command with `on_failure: retry` repeats this on every attempt.
- Acceptance broken: the statement "elapsed time that excludes the store time of the call", and
  the family summary.
- Fix to name: add the elapsed time of a failed call to the store time (`store_time`) without
  observing a histogram sample.

F2 CONFIRMED / introduced / warning: a reset of a host that was given its stores counts records
as uncatalogued, which the code calls a bug.
- What was measured: `adversary_w39_u4.rs:165`. Each of the 3 rally components counts 2
  uncatalogued records after one reset.
- Cause: `crates/spindle-host/src/host.rs:3108` (`removed_all`) scans every entity of the IR in
  each component's store. The scan is now timed (`crates/spindle-telemetry/src/kernel.rs:96`),
  and a scan of an entity the component does not own has no catalogue entry. The
  `Counters::uncatalogued` doc (`counters.rs:22-23`) says such a record "is a bug in whatever
  reported it".
- What reaches it: `POST /api/reset` on a supplied store (PostgreSQL, IndexedDB) with 2 or more
  components that own entities.

F3 CONFIRMED / introduced / note: two store calls made during a command are not timed and so
count as decision time.
- `Store::counts` at `crates/spindle-kernel/src/execute.rs:2139`: the Integer identity redraw
  calls it during a command, and through `Routed::counts` it also counts foreign entities.
  D2 excludes `counts` only "at open".
- `commit_events` with no events (`execute.rs:1914`, `:2015`): this applies only to a supplied
  store that does work for an empty call.
- No case was written for either.

F4 CONFIRMED / introduced / note: `crates/spindle-telemetry/src/frame.rs:38`. A catalogue now
holds 2 histograms per command, 1 per event and 2 per owned entity, so the frame limit allows
about a third of the commands it allowed before. A frame over the limit is dropped whole.
Nothing found that reaches it with the specifications in the repository.

## 5. Attacked and not broken

- A read of another component's store through `Routed` is excluded from the decision, and its
  time is counted on the component that owns the entity (green case).
- The `domain` label is the qualified domain (green case).
- Recording through `Record::Stored` and `Record::Decided` takes no lock and allocates nothing.
  `blocking.rs` covers `load`, `scan`, `commit` and `decided`. By reading, `commit_all`,
  `remove` and `commit_events` add no allocation. `Host::execute` now allocates one `Vec` per
  command, which is outside the recording contract.
- Instant::now count, by reading: `Host::execute` makes 2 calls, the same as before; each timed
  store call makes 2.
- Aggregated mode empties `domain` and `name`, and `kind` stays at a fixed value, so cardinality
  stays bounded (unit test in `metrics.rs`).
- Label values cannot break the exposition: they are ESS qualified identifiers and cannot
  contain quotes.
- Docs tables match the families, labels and dotted names in `FAMILIES`, `families.json` and
  `describe`.
- Every command execution goes through `Host::execute`, the only caller of `executed` and
  `decided`, so the retry, refusal and conformance paths record the decision consistently.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path>

## 7. Findings block

```findings
- file: crates/spindle-telemetry/src/kernel.rs
  line: 111
  category: acceptance
  severity: blocker
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a write the store took 50 ms over and refused adds nothing to the store time, so the decision histogram holds those 50 ms
- file: crates/spindle-host/src/host.rs
  line: 3108
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: a reset of supplied stores scans entities the component does not own, now timed, and counts them uncatalogued, which the Counters doc calls a bug
- file: crates/spindle-kernel/src/execute.rs
  line: 2139
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: Store::counts called during a command (Integer identity redraw, Routed::counts) is not timed and counts as decision time
- file: crates/spindle-telemetry/src/frame.rs
  line: 38
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the per-command, per-event and per-entity histograms cut the frame limit's capacity to about a third of the commands, and an oversized frame is dropped whole
```
