---
format: aep.planning-md/3
id: review-result:wave40-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 40 U3
relations:
- reviews: story:qemu-tcp-test-intermittent
revision: 1
---
unit: wave 40 U3 story:qemu-tcp-test-intermittent; findings cover 7df77f194 (unit head), cases committed at 1824c3b19 on adv/w40-u3
verdict: CONFIRMED
cases: executed 35→37, red 1
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 9 paths, all in the assigned scratch (part 6)
needs-coordinator: none

## 1. Diff

`git --no-pager diff --stat 7df77f194 HEAD`:

```
 .../tests/spindle-qemu/adversary_w40_u3.rs         | 209 +++++++++++++++++++++
 crates/spindle-qemu/tests/spindle-qemu/main.rs     |   2 +
 2 files changed, 211 insertions(+)
```

Both paths are test files. No implementation file touched.

## 2. Cases added

File: `crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs` (+ `mod adversary_w40_u3;` in
`main.rs`, Linux only). Host-only, loopback, no VM. Method: the caller sets `SO_RCVBUF` to the kernel
minimum before it connects, sends a 6000-byte line and reads nothing for a while. Part of the
6006-byte reply stays unsent and unacknowledged: that is how a loopback test holds a reply
unacknowledged without a VM, as a stand-in for a lost segment or a stalled calling guest.
`SPINDLE_QEMU_PROBE_UNDER_TEST` points the module at another probe binary for a mutant run.

A. `a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged`: the caller reads
nothing for 7 s. Asserts: if the probe exits in that time, it does not exit 0. **Red now.** 5.1 s
(over 5 s; bounded by the 5 s linger plus polling). Run alone, first run on the tree:

```
cargo nextest run --locked -p spindle-qemu -E 'test(=adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged)'
        FAIL [   5.084s] (1/1) spindle-qemu::spindle-qemu adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged
    thread 'adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged' (3931202) panicked at crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:163:9:
    the serving probe exited exit status: 0 and printed "served 127.0.0.1:36848" while its caller had received and acknowledged 1152 of the 6006 bytes of its reply: in a guest init powers off now, the rest of the reply is lost, and the probe reported it served
     Summary [   5.085s] 1 test run: 0 passed, 1 failed, 36 skipped
exit 100
```

B. `a_serving_probe_runs_until_its_reply_is_acknowledged`: the caller reads nothing for 2 s, then
reads the whole reply. Asserts: the probe still runs at 2 s, the full reply arrives, and the probe
then exits 0. **Green on the head** (2.08 s). This kills a mutant the unit's suite misses. Run alone
against a stand-in of `serve` with `linger(&stream, LINGER)?;` removed (scratch
`mutant_no_linger.sh`: socat, plain close, prints `served`, exits 0), on this host:

```
slot --here --timeout 10m sh .../u3/mutant.sh
thread 'adversary_w40_u3::a_serving_probe_runs_until_its_reply_is_acknowledged' (4023984) panicked at crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:188:9:
the serving probe exited exit status: 0 and printed "served 127.0.0.1:0" while its caller had received and acknowledged 4 of the 6006 bytes of its reply: in a guest init powers off now and the rest of the reply is lost
        FAIL [   1.027s] (1/1) spindle-qemu::spindle-qemu adversary_w40_u3::a_serving_probe_runs_until_its_reply_is_acknowledged
exit 100
```

The stand-in is socat, not a recompiled probe. A compile under `~/.cache` was refused by slot, and
`--here` refuses compiles. The unit's own host case (`probe.rs`) reads the reply before it starts
polling, so on loopback the reply is already acknowledged and a probe that skips the linger passes it.
I did not run it against the stand-in: it reads `env!` and has no override, and I may not change it.

## 3. Suite run (after the cases existed)

`slot --here --timeout 20m sh .../u3/suite.sh` (`task vm:guest-binaries`, then
`SPINDLE_GUEST_BIN_DIR=… cargo nextest run --locked --no-fail-fast -p spindle-qemu --run-ignored all`):

```
    Starting 37 tests across 5 binaries
        PASS [   2.072s] (13/37) spindle-qemu::spindle-qemu adversary_w40_u3::a_serving_probe_runs_until_its_reply_is_acknowledged
        FAIL [   5.462s] (27/37) spindle-qemu::spindle-qemu adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged
        PASS [   0.064s] (32/37) spindle-qemu::spindle-qemu probe::a_serving_probe_exits_once_its_reply_is_sent
        PASS [   4.867s] (35/37) spindle-qemu::spindle-qemu microvm::two_qemu_instances_reach_each_other_over_tcp
        PASS [  33.832s] (37/37) spindle-qemu::spindle-qemu adversary::no_process_outside_the_launcher_receives_the_vm_network
     Summary [  33.836s] 37 tests run: 36 passed (1 slow), 1 failed, 0 skipped
        FAIL [   5.462s] (27/37) spindle-qemu::spindle-qemu adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged
error: test run failed
exit 100
```

(The other 32 lines are PASS; the full log is `suite.log` in scratch.) The step took 33.8 s. The
slowest case, `adversary::no_process_outside_the_launcher_receives_the_vm_network` at 33.8 s, was
already in the tree. `executed 35→37`: the 35 is this run's 37 minus my 2 cases. I did not run the
suite again with my cases deselected.

## 4. Findings

F1. `crates/spindle-qemu/src/bin/probe.rs:104-106`. Verdict INFEASIBLE, origin introduced, severity
warning.
- **What was measured:** `adversary_w40_u3.rs:163`. The caller had acknowledged 1152 of 6006 reply
  bytes when the linger ran out. The probe exited 0 and printed `served`, exit 100. Linux `close`
  returns 0 when a non-zero linger expires, and `drop(stream)` ignores the result anyway, so the
  probe cannot tell "acknowledged" from "linger ran out". At base abfc0ebe0 (read with `git show`,
  not run), `read_to_end` held the probe until the caller closed, which implies the caller had read
  the reply. On a timeout it exited 1 with `waiting for <peer> to close`. So the change turns a
  named server-side failure into a silent success.
- **What reaches it:** the calling guest has to leave the reply unacknowledged for 5 s: a vCPU stall
  on a loaded host, or about 4 or more lost retransmissions on QEMU's multicast UDP network. Nothing
  shows this happening: the implementor reported 20 of 20 runs, and this suite's run took 4.9 s.
- **If it happens:** east fails at `EXCHANGE` (30 s) with a read timeout, while west's console says
  `served` and it exits OK. The report shows a contradiction instead of naming the cause, which the
  story's Outcome asks for ("or its failure names the cause").
- **Fix (named, not applied):** after the reply, call `shutdown(Write)` and poll `SIOCOUTQ` (or
  `TCP_INFO` until FIN_WAIT2) up to `LINGER`. If unacknowledged bytes remain, return
  `Err("reply to {peer} not acknowledged within 5s")`.

F2. `crates/spindle-qemu/tests/spindle-qemu/probe.rs:51-58`, the unit's host case, which guards
`probe.rs:104`. Verdict CONFIRMED, origin introduced, severity warning.
- **What was measured:** the case reads the reply before it polls. On loopback the reply is
  acknowledged at once, so the case cannot tell a lingering close from a plain one, and nothing else
  in the suite checks that the linger holds. Dropping `linger(...)`, `l_onoff: 0` or `LINGER = 0` (an
  abortive RST close) all leave the suite green, except for the VM pair, which fails only now and
  then.
- **What reaches it:** any later edit of `serve`. Case B (`adversary_w40_u3.rs:188`) is green on the
  head and red against the no-linger stand-in (part 2). It closes the gap; no implementation change
  is needed.

F3. `crates/spindle-qemu/tests/spindle-qemu/microvm.rs:315` with `crates/spindle-qemu/src/bin/probe.rs:37`.
Verdict CONFIRMED, origin introduced, severity note.
- **What was measured (by reading, no case):** the pair's one deadline is 50 s. East runs
  `call … ping-from-east` with the default `--within 60`. If west never listens, east would report
  `connect …: refused` only at 60 s. The test stops it at 50 s, so east's console never shows its own
  failure, and the report shows only "still running" with `exit never`.
- **What reaches it:** west failing to boot or to bind. That is not observed.
- **Fix (named, not applied):** pass `--within 40` in the test's call command.

## 5. Attacked, could not break

- Other probe callers (`adversary.rs:342`, `:384`, `:494`): two run `serve` as a guest that is never
  called, and one runs `call` to a guest that does not exist. The linger path is not reached, and all
  three pass in part 3.
- Unread caller data at close: Linux sends an RST and drops the unsent reply. The in-tree `call`
  sends exactly one line, and `BufReader` consumes it, so nothing reaches this path. I did not write
  a case for it.
- Failure report: each of the five assertions (`:296`, `:300`, `:301`, `:302`, `:306`) prints `report`. The
  report holds both `times()` lines, both consoles and both `qemu.log` files. A VM still running is
  stopped before the report is built. The boot marker `spindle-init: eth0` matches both the success
  line and the error line of `init/guest.rs:49-50`.
- 50 s deadline under load: the tcp pair took 4.9 s in a 37-case run at 8 threads with VM cases in
  parallel, under nextest's 60 s terminate bound. I did not produce a load case that exceeds it.
- Unit's host case (`probe.rs`): it fails at 5 s for the right reason against the base `read_to_end`
  (read from base). Its weakness is F2.

## 6. Paths written outside the worktree

- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- <local path>
- this report: <local path>
- the suite run rebuilt `target/x86_64-unknown-linux-musl/release` inside the worktree (`task vm:guest-binaries`)

## 7. Findings block

```findings
- file: crates/spindle-qemu/src/bin/probe.rs
  line: 104
  category: acceptance
  severity: warning
  verdict: INFEASIBLE
  origin: introduced
  message: when the 5 s linger expires with the reply unacknowledged, serve exits 0 and prints `served`, so a lost reply reads as west OK and east timed out rather than naming the cause (red case adversary_w40_u3.rs:163)
- file: crates/spindle-qemu/tests/spindle-qemu/probe.rs
  line: 51
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the unit's host case reads the reply before polling, so removing or zeroing the SO_LINGER leaves the suite green; adversary_w40_u3.rs:188 kills that mutant
- file: crates/spindle-qemu/tests/spindle-qemu/microvm.rs
  line: 315
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the 50 s pair deadline is shorter than east's default `call --within 60`, so east's own connect failure can never reach its console before the test stops it
```
