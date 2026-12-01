---
format: aep.planning-md/3
id: review-result:wave58-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 58 U1
relations:
- reviews: story:deployed-queue-gauges
revision: 1
---
unit: wave 58 U1 story:deployed-queue-gauges, unit commit 4feefb786 (cases at 360cc73e8 on adv/w58-gauges)
verdict: NEEDS-CHANGE (two red cases on the unit commit; one mutant of `queue_source` the unit's suite misses, caught by an added case)
cases: executed 43→44 (spindle-telemetry), 350→353 (spindle-host), 345→348 (spindle-ingress), red 2
origin: introduced 5 / pre-existing 1 / undecided 0
wrote-outside-worktree: 12 paths, all in the assigned scratch directory (part 6); the mutant copy is deleted
needs-coordinator: the 7 added cases move `test.workspace.tests` in `kpi/baseline/test.json` by 7 if adopted; the mutant run did not start (the pool refused it for disk space, part 3); whether the cost in F1 is the operator's (D1 accepted building a snapshot where `queues` is read, without a figure)

## 1. Diff (`git --no-pager diff --stat 4feefb786 360cc73e8`)

```
 .../tests/spindle-host/adversary_w58_u1.rs         | 180 ++++++++++
 crates/spindle-host/tests/spindle-host/main.rs     |   2 +
 .../tests/spindle-ingress/adversary_w58_u1.rs      | 363 +++++++++++++++++++++
 .../spindle-ingress/tests/spindle-ingress/main.rs  |   1 +
 .../tests/spindle-telemetry/adversary_w58_u1.rs    |  84 +++++
 .../tests/spindle-telemetry/main.rs                |   1 +
 6 files changed, 631 insertions(+)
```

All six paths are test files. No implementation file was touched.

## 2. Cases added

First run, cases alone:
`cargo nextest run -p spindle-telemetry -p spindle-host -p spindle-ingress --locked --no-fail-fast -E 'test(adversary_w58_u1)'`
exited 100: 7 run, 3 passed, 4 failed. Two of the four failures were a fault in a case: the
inline specification of the ingress module was refused (`empty_change` for two outcomes that
emit nothing, `duplicate_declaration` for a system header in each domain file). That is not a
finding. The specification was fixed (each outcome emits an event, the domain files carry no
header). The rerun of the ingress cases alone exited 100: 3 run, 2 passed, 1 failed (case 6).

1. `an_idle_host_with_a_queue_source_builds_a_snapshot_per_reading_not_per_delivery`
   (`crates/spindle-host/tests/spindle-host/adversary_w58_u1.rs:143`). It runs `rally-player-west`
   alone (`Host::component`, `laptop-processes.toml`), as a component process does. It calls
   `Host::deliver` 1,000 times idle without a reader, then 1,000 times holding
   `queue_source(host.reader())`, and reads the source once. It allows at most 2 snapshots.
   **RED now** (0.035 s):
   ```
   1000 idle deliveries: 0 allocations without a queue source, 31000 with one; 1000 snapshots built for one reading
   panicked at crates/spindle-host/tests/spindle-host/adversary_w58_u1.rs:167:5:
   an idle host holding a queue source built 1000 snapshots over 1000 deliveries for one reading (QueueReading { outbox: None, unacknowledged: [], pending_ticks: [] }); 31000 allocations against 0 without one
   ```
   (`:175` after rustfmt.)
2. `a_queue_source_reads_its_hosts_own_snapshot` (host `:61`). This is rally on `Host::new` with
   a manual clock: `OpenMatch`, then `start("tick")`, then a source over `host.reader()`.
   - Before the first deadline, nothing is listed.
   - After the clock moves 1 s, with no call on the host, `pending_ticks == [tick 1]`.
   - After `host.advance()`, it is `[tick 0]`, still listed (D3).
   - `outbox` stays `None`, and `unacknowledged` stays empty.

   **GREEN now** (0.046 s). It catches mutant M1 (part 3).
3. `an_envelope_staged_after_the_readings_clock_is_aged_0` (host `:114`). An outbox of 1 whose
   oldest envelope was staged 5 s after the reading's clock (the clock went back) reads
   `{envelopes: 1, oldest_age_us: 0}`. **GREEN now**.
4. `reportable_queues_on_fixtures_with_no_mixed_or_only_at_most_once_bindings`
   (`crates/spindle-ingress/tests/spindle-ingress/adversary_w58_u1.rs:208`).
   - These components report nothing:
     - `notes`: `pad` and `shelf`, with one `at_most_once` binding;
     - `adversary-served-cascade`: `desk` and `audit`, with one `at_most_once` binding;
     - `adversary-delete`: `shelf`, with no binding.
   - `of("no-such-component")` is `None`.
   - An inline two-component specification mixes the kinds of binding:
     - `keep-sure` is `at_least_once` and `keep-maybe` is `at_most_once`, both from `left` to
       `right`;
     - `hear-back` is `at_least_once`, from `right` to `left`;
     - `beat` is periodic, on `left`'s command.
   - On it, `left` reports exactly {`keep-sure` → `mixed.right`} unacknowledged and {`beat` →
     `mixed.left`} pending, and `right` reports exactly {`hear-back` → `mixed.left`}.

   **GREEN now** (0.009 s).
5. `a_frame_writes_no_binding_its_component_may_not_report` (ingress `:277`).
   - A frame of `right-0` that names `keep-sure` and `beat`, in both families, writes no binding
     line.
   - A frame of `left-0` names `beat`, `hear-back`, `keep-maybe` and `keep-sure"} 1\nspindle_injected{a="b`
     as unacknowledged, and `keep-sure` and `beat` as pending. It writes exactly one line, the
     pending `beat`.
   - `left-0` with `keep-sure` unacknowledged writes exactly its labelled line.

   **GREEN now** (0.007 s).
6. `the_outbox_age_is_listed_from_the_first_frame_that_finds_it_above_0` (ingress `:334`).
   - Setup: the outbox of `notice-source` holds 1 envelope, staged at the reading's own instant,
     so its age is 0. It is read by `QueueListing` and written by `deployment_exposition`.
   - It asserts that `spindle_outbox_envelopes … 1` is written, and that
     `spindle_outbox_oldest_age_seconds` is not, because that series was never above 0.

   **RED now** (0.007 s):
   ```
   panicked at crates/spindle-ingress/tests/spindle-ingress/adversary_w58_u1.rs:357:5:
   the age is 0 and was never above 0, so its series is not written yet:
   ...
   spindle_outbox_envelopes{component="notice-source",placement="notice-source-0"} 1
   spindle_outbox_oldest_age_seconds{component="notice-source",placement="notice-source-0"} 0
   ```
   (`:359` after rustfmt.)
7. `the_reads_variable_names_queues_among_other_words_or_not_at_all`
   (`crates/spindle-telemetry/tests/spindle-telemetry/adversary_w58_u1.rs:58`).
   - These values carry the reading: `queues`, `parts,queues`, `queues,parts`, ` queues `,
     `parts, queues` and `,queues,`.
   - These values carry none: the empty string, `,`, `parts`, `QUEUES`, `Queues`, `queue`,
     `queues2`, `queues;parts`, `queues parts` and `parts:queues`.

   **GREEN now** (0.014 s).

No case runs over 0.06 s.

## 3. Suite, run after the cases existed

- `cargo nextest run -p spindle-telemetry --locked --no-fail-fast` exited 0:
  `Summary [0.900s] 44 tests run: 44 passed, 0 skipped`. With `-E 'not test(adversary_w58_u1)'`:
  `Summary [0.866s] 43 tests run: 43 passed, 1 skipped`, exit 0.
- `cargo nextest run -p spindle-host --locked --no-fail-fast` exited 100:
  `Summary [2.805s] 353 tests run: 352 passed, 1 failed, 20 skipped`. The failure is case 1. With
  `-E 'not test(adversary_w58_u1)'`: `Summary [3.267s] 350 tests run: 350 passed, 23 skipped`,
  exit 0.
- `cargo nextest run -p spindle-ingress --locked --no-fail-fast` exited 100:
  `Summary [6.712s] 348 tests run: 347 passed, 1 failed, 0 skipped`. The failure is case 6. With
  `-E 'not test(adversary_w58_u1)'`: `Summary [8.195s] 345 tests run: 345 passed, 3 skipped`,
  exit 0.
- `cargo clippy -p spindle-telemetry -p spindle-host -p spindle-ingress --tests --locked -- -D warnings`
  exited 0. `rustfmt --check --edition 2024` is clean on the three new files.

Mutant run, on a `git archive` copy of 4feefb786 plus the host test files, in the scratch
directory:

- **M1**, `crates/spindle-host/src/host/queues.rs:243`: `queue_source` reads `Queues::default()`
  instead of `reader.queues()`.
  - Command: `cargo nextest run -p spindle-host --locked --no-fail-fast -E 'test(adversary_w58_u1) | test(a_queue_reading_lists_an_entry_from_its_first_value) | test(adversary_w45_u1)'`.
  - The run did not start: `slot: job 86564 waiting: 36.6 GB free ... builds need 40.0 GB`. It
    was cancelled (exit 130), and the copy (59 MB) was deleted.
  - Reading the cases, not run: `git grep queue_source` finds no test that calls it. Its only
    callers are `component.rs:697` and the control fixture `:80`. The unit's host case drives
    `QueueListing::reading` with a hand-built `Queues`. The CLI case asserts only
    `frame.queues.is_some()` (`run_component.rs:805`), which `Some(QueueReading::default())`
    passes. The control cases send the fixed setting `queue_reading`, and their `shelf-0` check
    is an absence. So M1 leaves the unit's suite green. Under M1, case 2 lists no tick and fails
    its `[tick 1]` assertion.

## 4. Findings (they cover 4feefb786)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-host/src/host.rs:1922 | NEEDS-CHANGE | introduced | With `SPINDLE_TELEMETRY_READS=queues`, every component process holds a reader for its life (`component.rs:692-704`). So its host builds a full queue snapshot on every `Host::deliver`, once per 1 ms turn, idle or not, while the sender reads one per period (1 s). Case 1 (red) measured 1,000 snapshots and 31,000 allocations per 1,000 idle deliveries, against 0 without a source. That is about 31,000 allocations a second per idle deployed component, for one reading a second. Wave 45's round 2 made "nobody reads, none built" the guard against this cost; now somebody always reads. Fix: build lazily (a dirty flag the reader resolves), or publish only when the sender's period elapsed. Severity: warning. | Every instance `deploy` launches: `launch_variables` sets the variable wherever it sets `SPINDLE_TELEMETRY`. |
| F2 | crates/spindle-host/src/host/queues.rs:185 | INFEASIBLE | introduced | `QueueListing` lists the outbox as one entry (`envelopes > 0 \|\| oldest_age_us > 0`). The served run's recorder lists `spindle_outbox_envelopes` and `spindle_outbox_oldest_age_seconds` each on its own (`metrics.rs` `queued`, `story:queue-families` D5). On a first reading with an envelope aged 0 µs, the control process writes `…oldest_age_seconds … 0` and a served run of the same snapshot does not (case 6, red). The acceptance line asks that "each of the four families' sample lines is `queued`'s line with `placement` appended". Fix: list per series in `QueueListing`, or write `oldest_age_us` only once it was above 0. Severity: note. | Only a reading taken in the same microsecond as the staging. On the system clock that is next to never; a manual clock reaches it. |
| F3 | crates/spindle-cli/tests/spindle-cli/run_component.rs:805 | CONFIRMED | introduced | The CLI case asserts `frame.queues.is_some()`. `shelf` never holds anything, so a component process that gave its sender `\|\| QueueReading::default()` instead of `queue_source(host.reader())` passes it. No case shows that a component process's frame carries its own host's values. Case 2 now covers `queue_source` (M1), but not the wiring at `component.rs:697`. Fix: a CLI case where something waits, such as rally-table's `tick` past its deadline. Severity: note. | Every deployed component process's reading goes through that wiring. |
| F4 | crates/spindle-telemetry/src/frame.rs:144 | CONFIRMED | introduced | `QueueReading`, `OutboxReading` and `BindingGauge` are `deny_unknown_fields`, but the read word names the field (`queues`), not its shape. A later release that adds a key to `QueueReading` would send it to this release's collector, which names `queues`. That collector's `FrameReader` refuses the line, and the collector closes the connection, which is the failure D1 exists to avoid. Each change of the shape needs a new word; nothing says so. Fix: say it at `READS_QUEUES` and in `docs/design/observe.md` § telemetry, or let the inner types accept unknown keys. Severity: note. Reasoned from the code, not run. | A control process of this release with an instance of a later release that grew the reading. |
| F5 | docs/design/observe.md:450 | CONFIRMED | introduced | The design still says "a component run on its own, which hands out none and calls `Host::deliver` every millisecond … build none". The unit edited the next lines, but under `deploy` every component process now hands out one (F1). Severity: note. | A reader of the design who sizes a deployed component's cost. |
| F6 | website/docs/concepts/observe.md:147 | CONFIRMED | pre-existing | "no served run starts a periodic binding yet, so `spindle_timer_pending_ticks` is not written by one" is false since `story:periodic-bindings-in-run` (implemented; the design doc at :451-453 says the opposite). The unit rewrote this sentence and kept the false clause. The same text is at the base (cccdb0bbb, :146-147). Severity: note. | A reader of the public docs. |

## 5. Attacked and not broken

- Older reader and newer frame: the field is sent only where the reads variable names `queues`.
  `Transmitter::frame` filters on `reads_queues`, and the component process and the fixture give
  a source only then. Case 7 covers the word among others, padded, and ten malformed values.
- Newer reader and older frame: the unit case reads a recorded sample. The schema and the Rust
  types agree on required and optional fields (`unacknowledged` and `pending_ticks` required,
  `outbox` optional).
- `GET /api/stream`: `Hub::frame` strips `queues` before `publish`. The replay at `subscribe`
  sends the published (stripped) history, not `last`.
- Label bounding:
  - The component label comes from the catalogue.
  - The domain comes from the control's model.
  - A binding is written only by the key it has in its own component's map for its own family.
  - Foreign bindings, the wrong family and an injected name write nothing (case 5).
  - Duplicate entries add into one series (`Samples::add`).
- `reportable_queues` against the host's labelling (`queues.rs:73-144`): the same `accepting`
  rule for ticks, and `at_least_once` with `publishes` for routes. It holds on 5 specifications
  (case 4 and the unit's case).
- D3 for bindings: `unacknowledged_by_binding` lists every `at_least_once` route at 0 too, so a
  listed binding never drops out of a reading. Case 2 shows the tick listed at 0.
- D7:
  - `Control::frame` drops a frame of an instance that is not running.
  - `Hub::state` clears the kept reading on any state other than `Running`.
  - Instances are never restarted or replaced under one id, so no stale reading of a replaced
    instance can be kept.
- Ages: the age of a later staging instant is 0 (case 3). An overflow saturates at `u64::MAX`,
  as in `queued`.
- The frame-size budget: 1,030,976 + 256 + 110 × 112 = 1,043,552 ≤ 1,048,576. The unit's size
  test builds 110 entries of 64-byte names with `u64::MAX` values.
- A one-process `run --observe`: `queued` is refactored onto the shared `outbox_gauges` and
  `binding_gauge`, keys and values unchanged. The suite's served-run queue cases pass (part 3).
- Launchers: Firecracker builds its own variables and sets no reads variable, as the docs say.
  QEMU passes the variables in a launch document, not on the kernel command line, so the new
  variable costs no command-line length.

## 6. Paths written outside the worktree

All under `<local path>`:

- `metrics.diff`, `commit-msg.txt`, `suites.sh`, `suites.done`
- `run1.log`, `run2.log`, `m1.log`, `clippy.log`
- `suite-spindle-telemetry.log`, `suite-spindle-telemetry-without.log`,
  `suite-spindle-host.log`, `suite-spindle-host-without.log`, `suite-spindle-ingress.log`,
  `suite-spindle-ingress-without.log`
- `U1-r1.md` (this report)
- `m1/` (the mutant copy): deleted.

## 7. Findings block

```findings
- file: crates/spindle-host/src/host.rs
  line: 1922
  category: judgement
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: every deployed component process holds a queue reader, so its host builds a snapshot on each 1 ms deliver (1,000 snapshots and 31,000 allocations per 1,000 idle turns) for one reading a second
- file: crates/spindle-host/src/host/queues.rs
  line: 185
  category: acceptance
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: QueueListing lists the outbox as one entry, so a first reading with an envelope aged 0 writes the age series that a served run of the same snapshot does not
- file: crates/spindle-cli/tests/spindle-cli/run_component.rs
  line: 805
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the CLI case asserts only that a frame carries some reading, so a component process wired to a default reading passes it
- file: crates/spindle-telemetry/src/frame.rs
  line: 144
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the reads word gates the field and not its deny_unknown_fields shape, so a later key in QueueReading would close this release's collector connection
- file: docs/design/observe.md
  line: 450
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the design still says a component run on its own builds no queue snapshot, which every deployed component process now does
- file: website/docs/concepts/observe.md
  line: 147
  category: contract-drift
  severity: note
  verdict: CONFIRMED
  origin: pre-existing
  message: the concepts page says no served run starts a periodic binding, false since periodic-bindings-in-run, in the sentence the unit rewrote
```
