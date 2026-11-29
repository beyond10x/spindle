---
format: aep.planning-md/3
id: review-result:wave42-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 42 U1
relations:
- reviews: story:view-read-families
revision: 1
---
unit: wave 42 U1 story:view-read-families, unit commit 6e5518c00; findings cover adv/w42-u1 at 4a6b58f8a (6e5518c00 plus test files only)
verdict: NEEDS-CHANGE
cases: executed 673→676, red 1
origin: introduced 6 / pre-existing 0 / undecided 0
wrote-outside-worktree: 9 paths, all in the assigned scratch directory
needs-coordinator: none

## 1. Diff (`git --no-pager diff --stat 6e5518c00 HEAD`)

```
 .../tests/spindle-cli/adversary_w42_u1.rs          | 105 ++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 .../tests/spindle-host/adversary_w42_u1.rs         | 108 ++++++++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
 .../tests/spindle-ingress/adversary_w42_u1.rs      | 138 +++++++++++++++++++++
 .../spindle-ingress/tests/spindle-ingress/main.rs  |   1 +
 6 files changed, 355 insertions(+)
```

Every path is a test file. Commit 4a6b58f8a on adv/w42-u1, not pushed.

## 2. Cases added

| Case | Asserts | Now |
|---|---|---|
| `crates/spindle-cli/tests/spindle-cli/adversary_w42_u1.rs` `play_prints_the_counters_the_getting_started_page_shows` | the counter names `play` prints under its first frame equal those in the first frame on `website/docs/getting-started.md` | **red** |
| `crates/spindle-host/tests/spindle-host/adversary_w42_u1.rs` `a_paged_read_returns_the_rows_of_its_page_not_its_total` | a page of 2 rows out of 5 (`org.bench.Paged`, total true) adds 2 to `rows_returned`, through `Host::listed_with` and through `Reader::listed_with` | green; guards the mutant in F3 |
| `crates/spindle-ingress/tests/spindle-ingress/adversary_w42_u1.rs` `a_view_request_answered_by_the_reader_counts_once` | `bind_reading`, host thread never serves: one GET of the view and one scrape give answered 1, refused 0, rows 2, histogram count 1, in the counters and in the scrape | green |

Red output from the run of that case alone, captured first (`cargo test -p spindle-cli --test spindle-cli adversary_w42_u1::`):

```
running 1 test
test adversary_w42_u1::play_prints_the_counters_the_getting_started_page_shows ... FAILED

failures:

---- adversary_w42_u1::play_prints_the_counters_the_getting_started_page_shows stdout ----

thread 'adversary_w42_u1::play_prints_the_counters_the_getting_started_page_shows' (200966) panicked at crates/spindle-cli/tests/spindle-cli/adversary_w42_u1.rs:99:5:
assertion `left == right` failed: printed but not documented: ["view.rally.table.MatchState.answered", "view.rally.table.MatchState.rows_returned"]; documented but not printed: []
west needs 3    east needs 3
+----------------+
|                |
|                |
|                |
|                |
|]       o      [|
|                |
|                |
|                |
|                |
+----------------+
command.rally.table.OpenMatch.opened 1
event.rally.table.BallMoved.appended 1
binding.east-watches.sent 1
binding.west-watches.sent 1
store.rows_written 1
store.bytes_written 359
view.rally.table.MatchState.answered 1
view.rally.table.MatchState.rows_returned 1

  left: {"binding.east-watches.sent", "binding.west-watches.sent", "command.rally.table.OpenMatch.opened", "event.rally.table.BallMoved.appended", "store.bytes_written", "store.rows_written", "view.rally.table.MatchState.answered", "view.rally.table.MatchState.rows_returned"}
 right: {"binding.east-watches.sent", "binding.west-watches.sent", "command.rally.table.OpenMatch.opened", "event.rally.table.BallMoved.appended", "store.bytes_written", "store.rows_written"}
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    adversary_w42_u1::play_prints_the_counters_the_getting_started_page_shows

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 914 filtered out; finished in 1.04s

error: test failed, to rerun pass `-p spindle-cli --test spindle-cli`
```

All other lines, `store.bytes_written 359` included, match the page exactly. Only the two view lines differ.
Host case alone: `1 passed ... finished in 0.01s`. Ingress case alone: `1 passed ... finished in 0.00s`.

## 3. Suite run (after the cases existed)

```
CARGO_INCREMENTAL=0 SLOT_TIMEOUT=30m cargo nextest run --locked --no-fail-fast -p spindle-telemetry -p spindle-host -p spindle-ingress
    Starting 636 tests across 7 binaries (15 tests skipped)
     Summary [  12.684s] 636 tests run: 636 passed, 15 skipped
exit 0

CARGO_INCREMENTAL=0 SLOT_TIMEOUT=30m cargo nextest run --locked --no-fail-fast -p spindle-cli -E 'test(/^observe::/) | test(/^adversary_w42_u1::/)'
    Starting 40 tests across 3 binaries (898 tests skipped)
        FAIL [   1.049s] (39/40) spindle-cli::spindle-cli adversary_w42_u1::play_prints_the_counters_the_getting_started_page_shows
     Summary [   1.311s] 40 tests run: 39 passed, 1 failed, 898 skipped
exit 100
```

The suite is red, so this pass succeeded. `before` = 673: these two runs with my three modules
taken out (676 − 3). I did not run the suite before the cases existed. Every case ran well
under 5 s.

## 4. Findings

| # | file:line | Verdict | Origin | Finding | What reaches it |
|---|---|---|---|---|---|
| F1 | `website/docs/getting-started.md:188` | NEEDS-CHANGE | introduced | The page's first frame (and its last frame at :229) shows what `play` prints. `play` now also prints `view.rally.table.MatchState.answered` and `.rows_returned`, because every `Host::view` the loop makes to draw the grid is counted (red case above). Fix: either the drawing read does not count (F2), or the page gains those lines (first frame 1 and 1; last frame one per frame drawn). | `b10x-spindle play examples/rally/ess`, the documented getting-started path |
| F2 | `crates/spindle-cli/src/component.rs:221` (also `crates/spindle-cli/src/main.rs:458`) | CONFIRMED | introduced | The runtime's own reads, made to draw the grid and check for a winner, are counted as view reads. In `play --component`/`deploy`, the table instance reports one `MatchState` read per tick in its telemetry frames although no client read the view. | `deploy examples/placements/rally-processes.toml`, `play --component rally-table` |
| F3 | `crates/spindle-host/src/host.rs:3708` | CONFIRMED | introduced | The acceptance says rows are "the rows of the answered page, not its total". No case in the unit reads a paged view. A mutant `Listed::returned` that returns `total.unwrap_or(rows.len())` would leave the unit's suite green (found by searching every `rows_returned` assertion; I did not build the mutant). Fixed by the added host case, which is green on the real code. | any served view with `paging: {total: true}` |
| F4 | `crates/spindle-ingress/src/answer.rs:402` | CONFIRMED | introduced | `viewed()` refuses an unparsable query value with 400 before the host reads, so that read is not counted. A parameter refused inside the host (`HostError::Parameters`, :438) counts as `refused`. The concept page says "a parameter refused" counts. Found by reading the code, not run. | a served view with a typed query parameter given text that does not parse |
| F5 | `crates/spindle-telemetry/src/frame.rs:41` | CONFIRMED | introduced | The note says the example catalogue is "checked below too". The new assert checks only its histograms (2·180+100+2·50+40 = 600 ≤ 600). The three counters per view in the same example are not checked against the 4,000 counters. | documentation of the frame bound only |
| F6 | `crates/spindle-ingress/src/answer.rs:468` | CONFIRMED | introduced | On a `single`-form route the answer carries one row, but `rows_returned` adds every row `listed_with` returned. This matches the story's wording (`Listed.rows.len()`), but the metric name "rows returned" no longer means the rows the caller received. | a view route bound with the `single` answer form over a view holding more than one row |

## 5. Attacked and not broken

- Double count through list → list_with → listed_with: the count is recorded only in `listed_with`. `list`/`list_with` delegate to it, on the host and on the reader.
- Reader position retries (reader.rs:401): the loop is inside `list_of`, and the read is recorded once, outside it.
- One HTTP request counted on both the reader and the host thread: `Pending::read` checks `reads()` before reading and never hands a read request back. The ingress case is green.
- Rows on a refused read: `Sink::viewed` passes 0 and `Counters` adds rows only for `Answered`. One-row found=1 and absent=0 are covered by the unit's test.
- NoView not counted; a view whose source no component owns is not counted on any component and is in no catalogue, so the two stay consistent.
- Catalogue owner vs `owner_of`: same rule (`owns.contains(source domain)`). The `uncatalogued() == 0` checks hold.
- FRAME_LIMIT compile-time asserts build. The first assert is unchanged, and the new one sums to exactly 600.
- Aggregated mode: `result` is in KEPT_LABELS, and the aggregated test lines for the three families pass.
- wasm: `cargo clippy --profile wasm-lint --target wasm32-unknown-unknown` with `clippy/wasm32` (std clock refused) over spindle-host, -telemetry, -ingress, -embed, -wasm passed (exit 0). `Instant` is `spindle_timer::Instant`.
- Family count 25 agrees across FAMILIES, families.json, observe.yaml, the generated MetricLabel schema, docs/design/observe.md and CHANGELOG. `CounterSource::View` already exists in the generated Rust and TS types.

## 6. Paths written outside the worktree

All under `<local path>`:

- `wasm-lint.log`
- `case-cli.log`
- `case-host.log`
- `case-ingress.log`
- `suite-1.log`
- `suite-2.log`
- `red.txt`
- `commit-msg.txt`
- `U1-r1.md` (this report)

Inside the worktree, the wasm lint wrote the build directory `target/wasm32-unknown-unknown/wasm-lint`.

## 7. Findings block

```findings
- file: website/docs/getting-started.md
  line: 188
  category: contract-drift
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: play now prints view.rally.table.MatchState.answered and .rows_returned under each frame, which the getting-started page's frames do not show
- file: crates/spindle-cli/src/component.rs
  line: 221
  category: judgement
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the runtime's own per-tick Host::view reads to draw the grid are counted as view reads, so a deployed table reports reads no client made
- file: crates/spindle-host/src/host.rs
  line: 3708
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: no case of the unit reads a paged view, so Listed::returned counting the total instead of the page's rows survives the unit's suite; the added host case catches it
- file: crates/spindle-ingress/src/answer.rs
  line: 402
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: a served read whose query value does not parse is refused 400 before the host reads and is not counted as refused, unlike a parameter the host refuses
- file: crates/spindle-telemetry/src/frame.rs
  line: 41
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the note says the example catalogue is checked, but only its histograms are asserted, not its three counters per view against the 4,000 counters
- file: crates/spindle-ingress/src/answer.rs
  line: 468
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: a single-form route answers one row while rows_returned adds every row the listed read returned
```
