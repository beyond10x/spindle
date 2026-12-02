---
format: aep.planning-md/3
id: review-result:wave60-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 60 U1
relations:
- reviews: story:request-span-tree
revision: 1
---
unit: wave 60 U1, story:request-span-tree, commit 107e20b3 (cases committed on adv/w60-spans as b9a864e9)
verdict: CONFIRMED
cases: executed 1130→1137, red 2
origin: introduced 3 / pre-existing 1 / undecided 0
wrote-outside-worktree: 14 paths under <local path> (part 6)
needs-coordinator: which side changes for the R21 case: the trace writer or problems' R21 (finding 2)

## 1. Diff stat (107e20b3..b9a864e9)

```
 .../adversary-w60-u1-cross-emit/domains/audit.yaml |  38 ++
 .../adversary-w60-u1-cross-emit/domains/desk.yaml  |  19 +
 .../adversary-w60-u1-cross-emit/system.yaml        |  39 ++
 .../adversary-w60-u1-escalate/domains/audit.yaml   |  42 ++
 .../adversary-w60-u1-escalate/domains/desk.yaml    |  55 ++
 .../fixtures/adversary-w60-u1-escalate/system.yaml |  55 ++
 .../adversary-w60-u1-loop/domains/ping.yaml        |  19 +
 .../fixtures/adversary-w60-u1-loop/system.yaml     |  29 ++
 .../tests/fixtures/adversary-w60-u1-memory.toml    |  15 +
 .../tests/spindle-cli/adversary_w60_u1.rs          | 570 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 11 files changed, 882 insertions(+)
```

Every path is a test file or a test fixture. No implementation file was edited, and I ran no mutants. I accidentally edited the existing fixture `adversary-served-cascade-retry/domains/desk.yaml` with a `perl -i` and restored it from `HEAD` before any commit. It is not in the diff.

## 2. Cases

Commit `b9a864e9`. Module `crates/spindle-cli/tests/spindle-cli/adversary_w60_u1.rs`. Every trace is checked against the Trace schema and `super::trace_nouns::problems`. The traced request log is checked against the RequestLog schema. The 7 cases take 1.06 s in total. The slowest is the runaway case at 0.65 s.

| case | state at 107e20b3 | what it shows |
|---|---|---|
| `a_replayed_dead_letter_is_a_console_trace_of_its_ingress_span_alone` | **red** | D5 A says a console request's trace is its ingress span alone. A dead letter replayed with `POST /api/dead-letters/replay` runs its command on the armed host thread, so the trace also holds a `command` span and an `external` span. |
| `a_command_emitting_another_domains_event_writes_a_trace_that_passes_the_rules` | **red** | A command that emits an event of another domain is valid ESS. Its event append becomes a store span with component `desk` and domain `relay.audit`. `problems` returns R21, so the Outcome rule "every trace a run writes passes `problems`" is broken. |
| `a_runaway_request_keeps_256_spans_and_counts_every_other` | green (guard) | A request that hits `DELIVERY_LIMIT` keeps 256 spans and writes `dropped_spans`. The 255 kept spans plus `dropped_spans` equal every command, store sample and delivery that ran (30,002). The trace passes the schema and `problems`. |
| `concurrent_requests_keep_their_own_spans` | green (guard) | 8 threads send 16 view reads and 16 `OpenMatch` requests at once. Each of the 33 traces holds only its own spans: a view trace is its root plus one view span, and a command trace has no view span. |
| `an_escalated_delivery_sits_under_the_refused_command` | green (guard) | The escalation's `binding` span sits under the refused attempt's `command` span and holds the command it invoked. |
| `observe_traces_is_refused_with_stdin_front_and_scenario` | green (guard) | With `--stdin`, `--front` or `--scenario` the run exits 2, names `--observe-traces` and never listens. |
| `the_trace_route_answers_a_known_id_exactly` | green (guard) | `HEAD` answers 405 with `Allow: GET`. An uppercase id, a trailing slash, an extra segment, and the route with no id each answer 404. |

Red output of `a_replayed_dead_letter_...`, run of the module alone (run2.log; line 370 after rustfmt):

```
panicked at crates/spindle-cli/tests/spindle-cli/adversary_w60_u1.rs:349:5:
assertion `left == right` failed: a console request's trace is its ingress span alone (D5 A): {
  "format": "spindle-trace/1",
  "spans": [
    {"duration_us": 1419, "kind": "console", "level": "ingress", "result": "ok", "span_id": "904a0bc93e8449d6", ...},
    {"component": "audit", "domain": "relay.audit", "kind": "command", "level": "command", "name": "relay.audit.Audit", "parent_span_id": "904a0bc93e8449d6", "result": "refused", ...},
    {"component": "audit", "kind": "external", "level": "external", "name": "relay.audit.Audit/rejected", "source": "file", ...}
  ], ...}
  left: [Some("ingress"), Some("command"), Some("external")]
 right: [Some("ingress")]
```

Red output of `a_command_emitting_...`, the case run alone (run5.log):

```
panicked at crates/spindle-cli/tests/spindle-cli/adversary_w60_u1.rs:78:5:
  { "access": "append", "component": "desk", "domain": "relay.audit", "kind": "event",
    "level": "store", "name": "relay.audit.Audited", "parent_span_id": "9e1110acaadd44ba", ... }
  left: ["R21 span 9e1110acaadd44bc: event Some(\"relay.audit.Audited\") is of relay.audit, which its component owns; the span says domain Some(\"relay.audit\"), component Some(\"desk\")"]
 right: []
```

Two of these cases failed first for other reasons, which I fixed before recording:
- In the first build, the runaway case was red at 30,002 against 30,003. That came from my own sum: `spindle_bindings_total{carried="delivered"}` rose by 10,001 while only 10,000 deliveries ran. This is finding 3, which predates the unit. The case now counts deliveries as bound commands, and it is green.
- The first form of the cross-emit fixture failed with 501 "desk does not publish relay.audit.Audited". That was a wrong fixture, not a finding. I reshaped the fixture before recording the red above.

## 3. Suite run (after the cases exist)

`SLOT_TIMEOUT=30m cargo nextest run -p spindle-cli -p spindle-telemetry --locked --no-fail-fast`

```
    Starting 1137 tests across 6 binaries (117 tests skipped)
        FAIL [   0.027s] adversary_w60_u1::a_command_emitting_another_domains_event_writes_a_trace_that_passes_the_rules
        FAIL [   0.031s] adversary_w60_u1::a_replayed_dead_letter_is_a_console_trace_of_its_ingress_span_alone
        FAIL [   0.010s] deploy::the_ui_is_served_from_the_binary
        FAIL [   0.033s] observe_panel::the_panel_may_be_framed
        FAIL [   0.034s] observe_panel::the_panel_is_one_self_contained_page
     Summary [  23.463s] 1137 tests run: 1132 passed, 5 failed, 117 skipped
exit 100
```

I ran the same command again with my module left out (`-E 'not test(/^adversary_w60_u1::/)'`): 1130 tests run, 1127 passed, 3 failed, 15.3 s, exit 100. The 3 failures are the same 3 UI tests. They fail in both runs because this worktree has no built UI (the build warns "ui/dist is missing"), so they have nothing to do with this unit or my cases.

`cargo clippy -p spindle-cli --tests --locked -- -D warnings` exits 0. `rustfmt --check` on the module is clean.

## 4. Findings (covering commit 107e20b3)

1. **Replay trace contradicts D5 A** (`crates/spindle-ingress/src/router.rs:401`). CONFIRMED, introduced, warning.
   - Measured: the replay case is red at `adversary_w60_u1.rs:370`.
   - What reaches it: any `run --observe --observe-traces` with the console on, which is the default on loopback, once a dead letter exists and someone replays it.
   - Cause: `Pending::traced` arms every request that is not `Hosted`, and `Console::Replay` runs `Host::replayed` → `attempt` → `execute` on the armed host thread.
   - Fix, one of:
     - do not arm console requests (`Asked::Console`) in `traced`;
     - or change D5 to say a replay's console trace holds the command it ran.

2. **Cross-domain event append fails R21** (`crates/spindle-ingress/src/observe/traces.rs:246`). CONFIRMED, introduced, warning.
   - Measured: the cross-emit case is red at `adversary_w60_u1.rs:78` with `problems` → R21.
   - What reaches it: a spec ESS 0.99.2 accepts, where a command emits an event another domain declares from an outcome with no row write. No example or existing fixture does this; my search of `examples/` and `crates/spindle-cli/tests/fixtures/` found none.
   - Cause: the span is truthful. The event is appended to the running component's store (`catalogue.rs`, `Key::Stored` per emitted event), but R21 requires a span's component to own its domain.
   - Fix, one of:
     - R21 accepts a store `append` of an `event` on the store of the component whose command emitted it;
     - or the writer leaves `component` off such a span.
   - The coordinator chooses.

3. **`delivered` over-counts on a runaway** (`crates/spindle-host/src/host.rs:3284-3285`, with `crates/spindle-channel/src/endpoint.rs:551`). CONFIRMED, pre-existing, note.
   - Measured: on a request that hit `DELIVERY_LIMIT`, `spindle_bindings_total{carried="delivered"}` rose by 10,001 while 10,000 bound commands ran (first run's red output: `rose [10001.0, 0.0, 10001.0, 10001.0]`, commands including the routed one).
   - Cause: `settle_here` calls `receive`, which counts the envelope as delivered, before the limit check. The check then neither invokes that envelope nor counts it as dropped, because `discard` only takes the ones still waiting.
   - Effect: on such a request the story's family equality (binding spans = rise of delivered) is off by one. The story claims that equality only for rally.
   - The order is the same at 29a5d843.

4. **Extra ring lock per request with tracing off** (`crates/spindle-ingress/src/router.rs:401` → `observe.rs:797`; `observe.rs:956`). CONFIRMED, introduced, note.
   - What happens: with `--observe` but without `--observe-traces`, `Pending::traced` calls `Recorder::traces`, which takes the ring mutex on every request. That happens on the read thread and on the host thread. The story says untraced cost is one thread-local read per sample and per host span call, nothing else.
   - With tracing on, the whole trace document (up to 256 spans, two UUIDs) is built inside the ring lock in `Recorder::record`, while the host and read threads wait on that same lock.
   - Fix: keep the flag as a `bool` beside the `Recorder` handle, and build the trace before taking the lock.
   - I wrote no case for this: lock counts are not observable from the tests.

## 5. Attacked and not broken

- A stale envelope, ticks, seeds, plain reset with or without a seed: the generation check suppresses every cross-arming parent, `reset_seeded` and the serve loop are never armed, and `Host::submit` runs no tick.
- Retries, escalation (a case is green), a 10,000-delivery runaway cut at 256 spans (a case is green; spans opened past the bound are counted exactly), concurrent view and command threads (a case is green).
- The trace route: methods, a malformed id, an unknown id, a trailing slash, an extra segment (a case is green). A trace and its record are inserted and dropped under one lock, so neither can outlive the other.
- Tracing off: unarmed paths allocate nothing (only `Option<SpanHandle>`/`Instant` copies), no record carries `trace_id`, the route answers 404 (the unit's guards).
- A collector panic or unbounded growth: frames are balanced on every host path (no `?` between open and close), names are interned only for kept spans, and `dropped` is a counter.
- Flags: `--observe-traces` is refused beside `--stdin`, `--front`, `--scenario` and `--component` (a case is green, plus the unit's case).

## 6. Paths written outside the worktree

All under <local path>
run1.log, run2.log, run3.log, run4.log, run5.log, probe.log, suite.sh, suite-after.log, suite-before.log, clippy.log, commit-msg.txt, U1-r1.md, xaccept/ (scratch copy of a fixture used to probe an ESS rule). Also the directory itself, created by me.

## 7. Findings block

```findings
[
  {"file": "crates/spindle-ingress/src/router.rs", "line": 401, "category": "contract-drift", "severity": "warning", "verdict": "CONFIRMED", "origin": "introduced", "message": "A console dead-letter replay runs its command on the armed host thread, so its trace holds command and external spans, where D5 A says a console request is its ingress span alone."},
  {"file": "crates/spindle-ingress/src/observe/traces.rs", "line": 246, "category": "acceptance", "severity": "warning", "verdict": "CONFIRMED", "origin": "introduced", "message": "A command emitting another domain's event writes a store append span whose component does not own the event's domain, and problems answers R21, so the run writes a trace that fails the rules."},
  {"file": "crates/spindle-host/src/host.rs", "line": 3285, "category": "boundary", "severity": "note", "verdict": "CONFIRMED", "origin": "pre-existing", "message": "At the delivery limit the envelope already received is counted delivered and then neither run nor counted dropped, so delivered exceeds the binding spans by one."},
  {"file": "crates/spindle-ingress/src/observe.rs", "line": 797, "category": "judgement", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "With tracing off every request takes the ring mutex for Recorder::traces on the read and host threads, and with it on the trace document is built inside that lock."}
]
```
