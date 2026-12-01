---
format: aep.planning-md/3
id: review-result:wave55-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 55 U1
relations:
- reviews: story:front-ingress
revision: 1
---
unit: wave 55 U1 story:front-ingress, unit commit 5c46b5705 (cases at 1df107e60 on adv/w55-front)
verdict: CONFIRMED
cases: executed 1005→1010 (spindle-cli), red 2
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 13 paths, all in the assigned scratch directory (part 6); the build node the build node also keeps a copy of one removed worktree directory
needs-coordinator: none

## 1. Diff (`git --no-pager diff --stat 5c46b5705 1df107e60`)

```
 .../tests/spindle-cli/adversary_w55_u1.rs          | 651 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 2 files changed, 652 insertions(+)
```

Both paths are test files. No implementation file was touched. One untracked directory was in
the worktree for three pool jobs and was removed before the commit (part 6).

## 2. Cases added

All five cases are in `crates/spindle-cli/tests/spindle-cli/adversary_w55_u1.rs`. The binary
under attack is this build's `b10x-spindle`, or the one `ADVERSARY_W55_U1_BIN` names, so a mutant
can be run against the same cases. The first run of the first four cases alone was
`cargo nextest run -p spindle-cli --locked -E 'test(adversary_w55_u1)' --no-fail-fast` (exit 100).
The fifth case was added later and run alone with `-E 'test(adversary_w55_u1_a_component_naming)'`
(exit 100). Line numbers in the captured output are from before `rustfmt`.

1. `adversary_w55_u1_an_answer_over_16_mib_is_relayed` (:426). A stub desk answers `Visits`
   with a 17 MiB JSON body. The case asserts that the front answers `200` with the same length.
   Outcome: "the same status and the same body bytes". **RED now** (0.04 s):
   ```
   panicked at crates/spindle-cli/tests/spindle-cli/adversary_w55_u1.rs:414:5:
   assertion `left == right` failed: the front relays desk's 17825805-byte answer: {"committed":"unknown","refused":"desk took the request at 127.0.0.1:38033 and gave no answer: length limit exceeded"}
     left: (502, 118)
    right: (200, 17825805)
   ```
2. `adversary_w55_u1_a_component_naming_its_secret_header_trusts_the_front` (:568). Desk runs as a
   real `run --component` with `--trusted-caller-header Spindle-Caller
   --trusted-caller-secret <f2> --trusted-caller-secret-header X-Front-Secret`, behind a proving
   front (`--trusted-caller-header X-Caller --trusted-caller-secret <f1> --front-secret <f2>`).
   A `RecordVisit` with the proof of `Member` must commit. **RED now** (0.03 s):
   ```
   panicked at crates/spindle-cli/tests/spindle-cli/adversary_w55_u1.rs:637:5:
   a RecordVisit proven at the front commits on desk started with --trusted-caller-secret-header: 403 {"actor":null,"refused":"not granted"}
   b10x-spindle: each request's caller is read from its X-Caller header (--trusted-caller-header) where it carries the proxy's secret, ... in its Spindle-Proxy-Secret header, and sent on to the component in Spindle-Caller beside the secret of --front-secret
   ```
3. `adversary_w55_u1_a_signal_waits_for_the_forward_under_way` (:346). This case catches a mutant.
   Ledger holds a forward. SIGTERM goes to the front, and the case waits until `/__spindle/ready`
   stops answering 200. It then asserts:
   - the front is still running 3 s later (the listener's close grace is 2 s);
   - after ledger is released, the client gets `201` and ledger's body;
   - the front exits 143.

   **GREEN now** (3.07 s, the only new case over 2 s). Mutant run: in a scratch copy, `front.rs:266`
   was changed from `Some((code, _)) if under_way.load(Ordering::SeqCst) == 0 => break code` to
   `Some((code, _)) => break code`, so the front stops at once on a signal. The copy was built on
   the pool node. Run against it with `ADVERSARY_W55_U1_BIN`:
   ```
   PASS [   1.018s] adversary_w55_u1::adversary_w55_u1_a_component_past_the_request_time_answers_504
   FAIL [   2.124s] adversary_w55_u1::adversary_w55_u1_a_signal_waits_for_the_forward_under_way
   panicked at crates/spindle-cli/tests/spindle-cli/adversary_w55_u1.rs:369:5:
   the front exited within 3 s of SIGTERM while a forward was under way (default --drain 20); its client got (0, [])
   ```
   No case in the unit's `front.rs` sends the front a signal (grep: no `kill_process`), so the
   mutant passes the unit's suite. This was reasoned, not run: the unit's cases use
   `CARGO_BIN_EXE` and cannot be pointed at the mutant.
4. `adversary_w55_u1_a_component_past_the_request_time_answers_504` (:400). With
   `--request-timeout 1` and ledger holding, the client gets `504` within 5 s, and desk still
   answers afterwards. **GREEN now** (1.02 s). It pins D5's `504`. No unit case sets the request
   time.
5. `adversary_w55_u1_a_component_trusting_flag_alone_exits_1` (:446). Each of these starts of
   `run --component` exits 1, names the missing flag (or "not reached over the network"), and
   writes nothing to stdout:
   - `--trusted-caller-header` without the secret;
   - the secret without the header;
   - `--trusted-caller-secret-header` alone;
   - both flags on rally's `rally-player-west`, which has no ingress.

   **GREEN now** (0.07 s). It pins the help text "One of the two flags without the other exits 1,
   and so does either on a component that is not reached over the network". No unit case runs these
   starts.

## 3. Suite, run after the cases existed

`cargo nextest run -p spindle-cli --locked --no-fail-fast` exited 100:
`Summary [10.037s] 1010 tests run: 1005 passed, 5 failed, 117 skipped`. The failures:

- my two red cases (1 and 2);
- `deploy::the_ui_is_served_from_the_binary`, `observe_panel::the_panel_is_one_self_contained_page`
  and `observe_panel::the_panel_may_be_framed`. These fail because this fresh worktree has no
  built UI (`ui/dist` missing). They are not findings.

The same command with `-E 'not test(adversary_w55_u1)'` exited 100:
`Summary [10.155s] 1005 tests run: 1002 passed, 3 failed, 122 skipped` (the 3 UI cases).

`cargo clippy -p spindle-cli --tests --locked -- -D warnings` exits 0, and `rustfmt --check` on the
new file is clean.

## 4. Findings (they cover 5c46b5705)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-cli/src/front.rs:44 (read at :431) | INFEASIBLE | introduced | `ANSWER_LIMIT` (16 MiB) cuts off a longer answer. The front then answers `502` with `committed: "unknown"`, also for a view read. The Outcome and the help say "the answer is the component's... its body as it came", and no document names the bound. Case 1 is red. Fix: name the bound in the `run` help, and answer a read that is over the bound without `committed: "unknown"` (or relay it). | A list view whose rows go over 16 MiB. A served run writes it whole. No example or fixture comes near that size, so nothing shown reaches it. Severity: note. |
| F2 | crates/spindle-cli/src/component.rs:80 (front side: front.rs:470, :473; doc: cli.rs:1348) | CONFIRMED | introduced | The `run --component` doc says `--trusted-caller-secret-header` "has its ingress trust the caller a front sends it". The front always sends `Spindle-Caller` and `Spindle-Proxy-Secret`, and no flag changes either name. So a component given `--trusted-caller-secret-header`, or a caller header other than `Spindle-Caller`, starts and then refuses every proven caller with `403`. It fails closed, so the problem is a misconfiguration nothing reports, not a breach. Case 2 is red. Fix: refuse `--trusted-caller-secret-header` with `--component` (and name `Spindle-Caller` as the only header that works), or give `--front` flags that name both headers. | Anyone who follows the `run --component` help that lists the three flags. Severity: warning. |
| F3 | crates/spindle-cli/src/front.rs:266 | CONFIRMED | introduced | No unit case sends the front a signal. A front that closes at once on SIGTERM drops the forwards under way and still passes the unit's suite, against the help's "drains the requests under way for up to --drain seconds and exits 130 or 143". Case 3 catches the mutant (run above). Fix: adopt case 3. | Every SIGTERM to a front, including deploy's stop of an instance. Severity: note. |
| F4 | crates/spindle-cli/src/component.rs:71 (also :446) | CONFIRMED | introduced | The refusals of `component::trusting` and the not-networked check in `component::run` have no unit case. A mutant that accepts a lone flag would stay green. This mutant was reasoned, not run. Case 5 pins all four refusals. | Every `run --component` given one trusted-caller flag. Severity: note. |

## 5. Attacked and not broken

- Trust boundary:
  - Client `Spindle-Caller`, `Spindle-Proxy-Secret` and `Authorization` are not forwarded (the
    builder adds only fixed headers).
  - The front's secret and the component's secret are read by the same `serve::secret`: one
    `\n` or `\r\n` is dropped, and an empty file or one that is not visible ASCII exits 1.
  - Non-ASCII caller attributes pass through: `Caller::proven` reads the header as bytes.
  - The component's `proven()` takes exactly one header (`once`) and compares the secret in
    constant time.
  - The token Guard is checked before the caller.
- Forwarding fidelity:
  - Status, body bytes, query, method and `Content-Type` are kept.
  - Response headers are dropped, but derived routes declare none (`--http` conflicts with
    `--front`), so nothing is lost.
  - A chunked request is refused `411` at the front, as on a served run.
- Request time:
  - The listener's `504` fires first at the same bound. The front's own timeout (front.rs:376,
    :397) only ends the forward thread, so its `504` text never reaches a client. This is a
    remark, not a defect.
  - A huge `--request-timeout` does not panic: tokio's `timeout` falls back to its far-future
    deadline.
- Routing:
  - `SPINDLE_INGRESS_OF_` cannot collide with `SPINDLE_INGRESS_FD`.
  - An off-loopback or malformed address is named (unit test).
  - The front sends `Host: 127.0.0.1:<port>`, which the Guard accepts for any loopback bind.
  - A view or command of a component that is not networked gets a front `404`.
- Refusals:
  - The D8 conflict list is covered by the unit case, which reads each error line.
  - `--front-secret` without `--front` exits 2 (`requires`).
  - The token comes from `/dev/urandom` hex (control.rs:163), so a token no header can carry is
    not reachable. The front does not check this and would answer `503 did not answer`. Not
    raised.
- `502 committed: "unknown"` also on a cut-off view read is D5 as written. Not raised.

## 6. Paths written outside the worktree

All are under `<local path>`:
`mutant/` (a `git archive` copy of 5c46b5705 with the drain mutant, and its local `target/`, about
1.2 GB), `mutant-build.log`, `mutant-build-remote.log`, `mutant-run.log`, `alone.log`,
`alone2.log`, `suite.log`, `suite-deselected.log`, `clippy.log`, `wait-for.sh`, `commit-msg.txt`,
`U1-r1.md`.

One untracked directory was in the worktree for three pool jobs and is gone:
`adversary-w55-mutant/`. It held the mutant source copy (58 MB), `run.sh` and, briefly, a locally
built mutant binary that failed on the node (glibc). It was removed before the commit. The node
the build node keeps its copy of that directory, including the mutant's `target/` that was built there.

## 7. Findings block

```findings
- file: crates/spindle-cli/src/front.rs
  line: 44
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a component answer over the undocumented 16 MiB ANSWER_LIMIT comes back as 502 committed unknown, also for a view read, against "the answer is the component's body as it came"
- file: crates/spindle-cli/src/component.rs
  line: 80
  category: contract-drift
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: run --component accepts --trusted-caller-secret-header (and any caller header name) as trusting the front, but the front always sends Spindle-Caller and Spindle-Proxy-Secret, so such a component refuses every proven caller 403
- file: crates/spindle-cli/src/front.rs
  line: 266
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: no unit case signals the front, so a front that closes at once on SIGTERM and drops forwards under way stays green; the added drain case catches it
- file: crates/spindle-cli/src/component.rs
  line: 71
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the refusals of a lone trusted-caller flag and of trusting on a component without ingress have no unit case; the added case pins all four
```
