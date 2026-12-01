---
format: aep.planning-md/3
id: review-result:wave54-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 54 U1
relations:
- reviews: story:test-step-headroom
revision: 1
---
unit: wave 54 U1 story:test-step-headroom, unit commit 68a041051 (cases at 69114d4d2 on adv/w54-headroom)
verdict: NEEDS-CHANGE
cases: executed 1025→1028 (spindle-cli + spindle-qemu), red 2
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 11 paths, all in the assigned scratch directory (part 6)
needs-coordinator: none

## 1. Diff (`git --no-pager diff --stat 68a041051 69114d4d2`)

```
 .../tests/spindle-cli/adversary_w31_u7.rs          | 40 ++++++++++++++++++++
 .../tests/spindle-qemu/adversary_w40_u3.rs         | 44 ++++++++++++++++++++++
 2 files changed, 84 insertions(+)
```

Both paths are test files. No implementation file was touched. One test-path file was in the tree
for one run and removed before the commit (part 6).

## 2. Cases added

1. `crates/spindle-cli/tests/spindle-cli/adversary_w31_u7.rs:1383`
   `adversary_w54_u1_a_cap_under_the_first_pause_bounds_the_first_pause_too`. Sets
   `backoff_cap_ms = 1`, which is inside the documented range of 1 to 60000. Asserts that every
   pause between two posts of one event is at most cap + 50 ms. **RED now.** Run alone
   (`cargo nextest run -p spindle-cli -E 'test(adversary_w54_u1)'`):
   ```
   b10x-spindle: ... was not posted: the HTTP call `hook` answered 503; posting it again in 100 ms
   b10x-spindle: ... was not posted: the HTTP call `hook` answered 503; posting it again in 1 ms
   panicked at crates/spindle-cli/tests/spindle-cli/adversary_w31_u7.rs:1409:5:
   backoff_cap_ms = 1 is the longest pause between two posts of one event, yet the pauses were [100.686446ms, 1.294769ms, 1.222157ms]
   ```
2. `crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:213`
   `adversary_w54_u1_a_serving_probe_given_a_linger_of_one_second_fails_at_one_second`. A probe
   started with `serve --linger 1` and a caller that never reads must end within 3 s, with a
   failing status. **GREEN now.** It is a mutant catcher. It was run against a stand-in for a
   mutant probe that ignores `--linger`: a POSIX sh wrapper that drops `--linger <n>`, passed in
   through the case file's own `SPINDLE_QEMU_PROBE_UNDER_TEST`. The existing shortened case
   stays green against that probe; the new case goes red:
   ```
   PASS [ 3.016s] adversary_w40_u3::a_serving_probe_does_not_report_success_for_a_reply_never_acknowledged
   FAIL [ 3.016s] adversary_w40_u3::adversary_w54_u1_a_serving_probe_given_a_linger_of_one_second_fails_at_one_second
   panicked at crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:225:16:
   a probe given --linger 1 ends within 3 s of an unacknowledged reply
   ```
3. `crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:233`
   `adversary_w54_u1_a_huge_linger_does_not_panic`. Runs `serve --linger 18446744073709551615`
   and asserts that the probe does not exit 101 (a Rust panic). **RED now.** Run alone:
   ```
   FAIL [ 0.027s] adversary_w40_u3::adversary_w54_u1_a_huge_linger_does_not_panic
   assertion `left != right` failed: the serving probe given --linger 18446744073709551615 panicked (exit 101)
     left: Some(101)
    right: Some(101)
   ```

## 3. Suite, run after the cases existed

`cargo nextest run -p spindle-qemu -p spindle-cli --locked --no-fail-fast` exited 100:
`Summary [13.178s] 1028 tests run: 1023 passed, 5 failed, 127 skipped`. The failures:

- my two red cases;
- `deploy::the_ui_is_served_from_the_binary` (`ui/dist/index.html: No such file or directory`);
- `observe_panel::the_panel_is_one_self_contained_page` and
  `observe_panel::the_panel_may_be_framed` (`ui/dist-panel/panel.html was not built`).

The last three fail because this fresh worktree has no built UI. They are not findings.

The same command with `-E 'not test(adversary_w54_u1)'` exited 100:
`1025 tests run: 1022 passed, 3 failed` (the 3 UI cases).

## 4. Findings (they cover 68a041051)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | crates/spindle-cli/src/egress.rs:577 | NEEDS-CHANGE | introduced | `let mut pause = FIRST_PAUSE` (100 ms) is not capped. With `backoff_cap_ms` from 1 to 99, the first pause is 100 ms, which breaks "the longest pause between two posts" in the field doc, in the refusal text and in `environment-and-admission.md`. Case 1 is red. Fix: start at `FIRST_PAUSE.min(cap)`, or raise the range's minimum to 100. | any environment document with `[http.<name>] backoff_cap_ms` under 100. This is a documented, accepted value. |
| F2 | crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs:146 | NEEDS-CHANGE | introduced | The shortened case names `--linger 1`, waits 3 s, and asserts only `if let Some(status)`. It passes when the probe has not exited, so a `serve` that ignores `--linger` passes it. The flag's plumbing in `serve` has no other case (`off_linux` reads only `--help`). Case 2 catches it (mutant run above). Fix: adopt case 2, or make the existing case require the exit. | the unit's own shortened test |
| F3 | crates/spindle-qemu/src/bin/probe.rs:125 (also :257) | INFEASIBLE | introduced | `Instant::now() + linger` panics on a huge `--linger`. Case 3 is red (exit 101). Fix: give clap a range, or use `checked_add`. | nothing found outside tests. The guest init passes no `--linger`, so this is a test and guest binary only. Severity: note. |
| F4 | crates/spindle-cli/src/component.rs:541 | CONFIRMED | introduced | The `run --component` default settle bound (`settle_within()` returns `SETTLE_WITHIN` when the setting is absent) is held only as "longer than 1.5 s". The case at `run_component.rs:1313` lets the default front wait out a 1.5 s desk. The host case pins `LinkSettings::DEFAULT`, but `admit` always overrides it with `linking.settle_within`. A mutant that returns, say, 2 s here would stay green. This mutant was reasoned, not run: building a mutated spindle-cli copy was out of reach. The acceptance line "without the setting the bound is 10 s" is not asserted. | every `run --component` / `play --component` without the setting, which is the product default path |

## 5. Attacked and not broken

- `backoff_cap_ms` range: 0 and 60001 are refused naming the field, the absent value is 5000, and the default is left out when the document is written. Non-numeric and negative values are TOML type errors.
- `fetch_seconds`: 0 and 61 are refused naming the field, the range and the default. The fetch case asserts "within 1 s", so a fetch that ignored the field would be caught.
- `settle_within`: 0, non-numeric and negative values are refused naming the variable. A huge value only feeds `elapsed() >= bound`, so it does not panic.
- `Limits::body_read`: a served run takes `..Limits::DEFAULT` (`main.rs:386-391`). The 2 s / 1 s case tells `body_read` from `head_read`. The console case still holds 10 s end to end.
- Shortened cases in ingress, host, channel, egress (cap 300 ms), w48_u1 and w43_u2: each still fails if its setting is ignored (status, peer named or "within 1s" text asserted).
- Fixture (read, not run beyond its own case):
  - The lock is `File::lock` (flock), which the kernel releases when a process dies.
  - A build goes to `.building-<pid>`, writes `key` last and publishes by `rename`. The published directory is checked for `key` under the lock, and reads happen under the lock.
  - The key covers `ess/`, the `ess-*` pins, the `ess` on PATH, and spindle-spec/src and spindle-conformance/src. `synthesize` uses no other spindle crate.
  - The concurrency case spawns 8 processes at once and would count 8 builds without the lock.
  - The cases still synthesising per test are on copies or small fixtures. The exception is `the_synthesis_refusals_are_listed`, which runs `conform` on `ess/` without `--suite`, and it needs the refusals.
- `cli.rs`, `REFUSED_WITH_COMPONENT`, `.config/nextest.toml` and `Taskfile.yml`: none is in the unit's diff.
- The docs for `fetch_seconds`, `backoff_cap_ms` and `settle_within` match the code, except for F1.

## 6. Paths written outside the worktree

All are under `<local path>`:
`egress-case.rs`, `probe-cases.rs`, `probe-ignores-linger.sh`, `wait-for.sh`, `commit-msg.txt`,
`qemu-alone.log`, `cli-alone.log`, `qemu-mutant.log`, `suite.log`, `suite-deselected.log`,
`U1-r1.md`.

One more path was in the worktree for one run and is gone: `crates/spindle-qemu/tests/probe-ignores-linger.sh`, the mutant stand-in, removed before the commit. The slot sync to the build node reported "keeps the server's extra files", so a copy may remain in that node's mirror of this tree.

## 7. Findings block

```findings
- file: crates/spindle-cli/src/egress.rs
  line: 577
  category: boundary
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: a backoff_cap_ms under 100 does not bound the first pause, which stays at FIRST_PAUSE 100 ms, against the documented longest pause between two posts
- file: crates/spindle-qemu/tests/spindle-qemu/adversary_w40_u3.rs
  line: 146
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the shortened serve case passes when the probe never exits, so a serve that ignores --linger stays green; nothing else exercises the flag
- file: crates/spindle-qemu/src/bin/probe.rs
  line: 125
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: --linger accepts any u64 and Instant::now() + linger panics with exit 101 on a huge value; only tests pass the flag
- file: crates/spindle-cli/src/component.rs
  line: 541
  category: mutant
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: the run --component default settle bound is held only as over 1.5 s, so a changed default survives and the acceptance's "without the setting the bound is 10 s" is not asserted
```
