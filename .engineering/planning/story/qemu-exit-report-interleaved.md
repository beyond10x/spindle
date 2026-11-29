---
format: aep.planning-md/3
id: story:qemu-exit-report-interleaved
kind: story
status: draft
title: The VM launchers read the guest's exit when a kernel message interleaves with it
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: crates/spindle-firecracker/src/lib.rs
- confidence: inferred
  path: crates/spindle-firecracker/tests
- confidence: cited
  path: crates/spindle-qemu/src/lib.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/microvm.rs
- confidence: inferred
  path: crates/spindle-target/src
revision: 5
---
# The VM launchers read the guest's exit when a kernel message interleaves with it

## Outcome

`spindle_qemu::reported_exit` (`crates/spindle-qemu/src/lib.rs:586`) and the Firecracker
launcher's `FirecrackerVm::guest_status` (`crates/spindle-firecracker/src/lib.rs:550-557`) read the
exit the guest init reported even when the guest kernel writes a message onto the serial console
inside init's report line. Lines are read at aaa03cb45 (`wave/44`).

## Why

PR 129 (wave 43), CI run 46268194077 attempt 1, job `Firecracker VM`:
`microvm::an_instance_started_through_the_target_contract_gets_the_ceiling` failed with
`left: Exit { code: None, signal: None }`, `right: Exit { code: Some(0), signal: None }`. The
console held

```
spindle-init: exit code=0[    6.041287] net eth0: Unexpected TXQ (0) queue failure: -5

[    6.053985] ACPI: PM: Preparing to enter system sleep state S5
```

The guest ended as it should; `reported_exit` splits the report at the first newline and parses
`0[    6.041287] net eth0: …` as the value, so a guest that exited 0 reads as one that reported
nothing. The kernel record ends with its own line end, and init's `\n` follows as an empty line:
`writeln!` through the stdout line buffer writes `…code=0` and `\n` separately, and a `printk`
writes to the UART between them. It is the day's third VM failure (after
`story:qemu-pair-reply-acknowledged` and wave 42's Firecracker ceiling); the operator ordered it
into wave 44 on 2026-11-29. The Firecracker launcher parses its own report (`exit status <n>`,
`crates/spindle-firecracker/src/bin/spindle-guest-init/guest.rs:98`, `:104-111`) by whole lines
against `GUEST_STATUS` (`crates/spindle-firecracker/src/lib.rs:54`) and has the same race.

## Decisions

- D1: a kernel record is `[`, optional spaces, one or more digits, `.`, exactly six digits, `]`,
  and the rest of its line up to and including its line end (`\r?\n`), the kernel's
  `[%5lu.%06lu]` prefix. The report is first read from the raw console by today's rule. Only when
  that gives no exit is the console read again with every kernel record removed, scanning from the
  first byte and removing each record where it starts, so a record cut by another record is
  removed with the bytes the inner one left. A console whose report reads today keeps today's
  reading, so this never turns an exit into none or into another value. A nested or cut record
  gives none or the value the guest wrote, never another number.
- D2: the removal is one pure function in `crates/spindle-target` (a dependency of both launchers;
  neither gains one). It returns the cleaned text and, for each kept byte, its offset in the raw
  text. `reported_exit` uses it; the Firecracker launcher gets a pure `&str` status parse that
  `FirecrackerVm::guest_status` calls, and that parse uses it. A status still counts only at the
  start of a cleaned line, so unprefixed guest program output (`spindle-guest-init/guest.rs:180-183`)
  is read as today.
- D3: `Kernel panic` is looked for in the raw text from the raw offset of the report's first byte
  on, kernel records included, so `code=0[ …] Kernel panic - not syncing: …` still reads as no
  exit (`reported_exit`'s documented rule, `lib.rs:580-585`).
- D4: init's writers in both guests stay as they are; the guest binaries are not rebuilt for this
  story.
- D5: the test helper `guest_lines` (`crates/spindle-qemu/tests/spindle-qemu/microvm.rs:149-155`)
  reads the console through the same removal, so a `guest| ` line cut by a kernel record reads
  whole in `facts` and `assert_guest_resources`. The timing marker `BOOTED` (`:331`) stays out.

## Acceptance

- `the_ci_console_of_run_46268194077_reads_exit_0`: the console above (with its lines before and
  after, as in the job log) gives `code 0` from `reported_exit`, once with `\n` line ends and once
  with `\r\n`.
- `a_value_cut_by_a_kernel_record_reads_whole`: `spindle-init: exit code=1[    6.041287] net eth0:
  …\n0\n` gives `code 10`.
- `a_prefix_cut_by_a_kernel_record_reads_whole`: `spindle-init: exi[    6.041287] …\nt code=0\n`
  gives `code 0`.
- `a_signal_cut_by_a_kernel_record_reads_whole`: `spindle-init: exit signal=9[    6.041287] …\n`
  gives `signal 9`.
- `a_panic_inside_the_report_reads_no_exit`: `spindle-init: exit code=0[    6.041287] Kernel panic
  - not syncing: …\n` gives none.
- `text_that_is_no_kernel_record_reads_no_exit`: `spindle-init: exit code=zero\n` and
  `spindle-init: exit code=0[not a record]\n` give none.
- `guest_text_with_short_brackets_is_kept`: `[1.5]` in guest output is not removed.
- `a_nested_kernel_record_never_gives_another_number`: a record cut by a second record inside the
  report gives `code 0` or none, never another value.
- `the_firecracker_status_cut_by_a_kernel_record_reads_whole`: the Firecracker pure parse reads
  `exit status 0` cut by the same kernel record as status 0.
- `a_guest_line_cut_by_a_kernel_record_reads_whole`: `guest_lines` reads `guest| cpus=2` cut by a
  kernel record after `guest| ` as `cpus=2`.
- The existing cases `a_report_the_guest_command_printed_is_not_taken_for_the_init_report` and
  `the_init_report_that_ends_a_line_wins_over_report_text_before_it`
  (`crates/spindle-qemu/tests/spindle-qemu/adversary.rs:206`, `:223`) pass unchanged.
- Each new case is a pure test without a VM, within 60 s.

## Scope

Derived 2026-11-29 by one scoping pass at aaa03cb45 (`wave/44`). Every line is **cited** or
**inferred**.

- `crates/spindle-qemu/src/lib.rs`: `reported_exit` `:586` (doc `:580-585`), `EXIT_REPORT` `:51`,
  its one caller `QemuInstance::finish` `:521`/`:531` — cited
- `crates/spindle-qemu/tests/spindle-qemu/adversary.rs:205-237`: the pure cases of
  `reported_exit`; the new cases go beside them — cited
- `crates/spindle-firecracker/src/lib.rs`: `GUEST_STATUS` `:54`, `FirecrackerVm::guest_status`
  `:550-557`, its callers `:543`, `:582` — cited
- `crates/spindle-firecracker/src/lib.rs` tests or `crates/spindle-firecracker/tests`: the
  Firecracker case — inferred
- `crates/spindle-target/src/lib.rs` or a new module of `spindle-target`: the removal of kernel
  records (D2) — inferred
- `CHANGELOG.md` `### Fixed` — inferred
- `crates/spindle-qemu/tests/spindle-qemu/microvm.rs`: `guest_lines` `:149-155`, used by `facts` `:421`
  and `assert_guest_resources` `:435`, `:578` (D5) — cited
- Not touched: the guest init writers (`crates/spindle-qemu/src/bin/init/guest.rs:55`,
  `crates/spindle-firecracker/src/bin/spindle-guest-init/guest.rs:98`) — cited
- Would collide with: no unit of wave 44 (merged) or wave 45 (in flight) touches `spindle-qemu`
  or `spindle-firecracker`; wave 44's U1 touched `crates/spindle-target/src/lib.rs` and is merged
  — cited
