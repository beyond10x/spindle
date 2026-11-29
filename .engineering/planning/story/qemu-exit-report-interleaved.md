---
format: aep.planning-md/3
id: story:qemu-exit-report-interleaved
kind: story
status: implemented
title: The VM launchers read the guest's exit when a kernel message interleaves with it
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: AGENTS.md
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
- confidence: cited
  path: crates/spindle-target/Cargo.toml
- confidence: inferred
  path: crates/spindle-target/src
revision: 13
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T14:27:05Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-11-29T14:27:06Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-11-29T15:22:10Z", actor: "human:operator", revision: 13, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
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
  `[%5lu.%06lu]` prefix. A record runs to the first line end after its start in the raw text, or
  to the console's end; a record prefix inside an earlier record is part of it, since the kernel
  writes a record whole under its console lock and records do not nest. One pass from the first
  byte removes them, linear in the console's length (adversary round 1). `reported_exit` takes
  the last report in the console with every record removed, which is the report that starts
  latest in the raw text; a cut report of init's therefore wins over
  earlier report-shaped guest output. A console with no record
  starting on the report's line reads as today.
- D2: the removal is one pure function in a new module `console` of `crates/spindle-target` (a
  dependency of both launchers; neither gains one); the crate's `Cargo.toml` description names it.
  It returns the cleaned text and its kept segments, each with its start in the cleaned and in the
  raw text, and maps a cleaned offset to its raw offset. The Firecracker launcher gets a pure
  `pub fn guest_status_on(console: &str) -> Option<i32>` that `FirecrackerVm::guest_status` calls.
  It reads the raw lines first, as today (`crates/spindle-firecracker/src/lib.rs:550-557`), and
  only when they give no status reads the cleaned lines; a status counts only at a line start, so
  unprefixed guest program output (`spindle-guest-init/guest.rs:180-183`) is read as today.
- D3: `Kernel panic` is looked for in the raw text from the raw offset of the report's first byte
  on, kernel records included, so `code=0[ …] Kernel panic - not syncing: …` still reads as no
  exit (`reported_exit`'s documented rule, `lib.rs:580-585`).
- D4: init's writers in both guests stay as they are; the guest binaries are not rebuilt for this
  story.
- D5: the test helper `guest_lines` (`crates/spindle-qemu/tests/spindle-qemu/microvm.rs:149-155`)
  splits the cleaned console into lines, so a `guest| ` line cut by a kernel record reads whole in
  `facts` and `assert_guest_resources`. A guest line that itself looks like a record after
  `guest| ` is removed and leaves `guest| ` on the next line; no case reads such a line. The
  timing marker `BOOTED` (`:331`) stays out.

## Acceptance

- `the_ci_console_of_run_46268194077_reads_exit_0`: the console above (with its lines before and
  after, as in the job log) gives `code 0` from `reported_exit`, once with `\n` line ends and once
  with `\r\n`.
- `a_value_cut_by_a_kernel_record_reads_whole`: `spindle-init: exit code=1[    6.041287] net eth0:
  …\n0\n` gives `code 10`.
- `a_prefix_cut_by_a_kernel_record_reads_whole`: `spindle-init: exi[    6.041287] …\nt code=0\n`
  gives `code 0`.
- `a_cut_report_wins_over_earlier_guest_report_text`: `guest|   summary: spindle-init: exit
  code=7\n` followed by `spindle-init: exi[    6.041287] …\nt code=0\n` gives `code 0`.
- `a_signal_cut_by_a_kernel_record_reads_whole`: `spindle-init: exit signal=9[    6.041287] …\n`
  gives `signal 9`.
- `a_panic_inside_the_report_reads_no_exit`: `spindle-init: exit code=0[    6.041287] Kernel panic
  - not syncing: …\n` gives none.
- `text_that_is_no_kernel_record_reads_no_exit`: `spindle-init: exit code=zero\n` and
  `spindle-init: exit code=0[not a record]\n` give none.
- `guest_text_with_short_brackets_is_kept`: `[1.5]` in guest output is not removed.
- `a_stamp_inside_a_kernel_record_is_part_of_it`: `spindle-init: exit code=0[    6.041287] net
  eth[    6.053985] x\n\n` gives `code 0`.
- `the_cleaned_offsets_point_into_the_raw_console`: a unit test of the `console` function: for a
  console with two records, each kept segment's raw start addresses the same bytes in the raw
  text, and the report's first byte maps to its raw offset.
- `the_firecracker_status_cut_by_a_kernel_record_reads_whole`: `guest_status_on` reads
  `spindle-init: exit status 0` cut by the same kernel record as `Some(0)`, and a console whose
  raw last status line is `spindle-init: exit status 3` gives `Some(3)`.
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
- `crates/spindle-target/src/console.rs` (new), `src/lib.rs` and `Cargo.toml` (description): the removal of kernel
  records (D2) — inferred
- `CHANGELOG.md` `### Fixed` — inferred
- `crates/spindle-qemu/tests/spindle-qemu/microvm.rs`: `guest_lines` `:149-155`, called at `:224`, `:316`, `:320`, `:422`
  (in `facts` and `assert_guest_resources`) (D5) — cited
- Not touched: the guest init writers (`crates/spindle-qemu/src/bin/init/guest.rs:55`,
  `crates/spindle-firecracker/src/bin/spindle-guest-init/guest.rs:98`) — cited
- Would collide with: no unit of wave 44 (merged) or wave 45 (in flight) touches `spindle-qemu`
  or `spindle-firecracker`; wave 44's U1 touched `crates/spindle-target/src/lib.rs` and is merged
  — cited

## Delivered

Wave 44, unit U3, merged into wave/44 at 474ae0fa5 (unit b0fe1a3fa and 5259be13f, adversary merge cd757beee of 7f1cb0594, round 2 3b01252f4). Added to the wave on the operator's order after the Firecracker VM job of PR 129 read no exit from a guest that exited 0. The adversary's blocker: with records removed last first, a record whose line end an inner record had removed ran on to the next line end, so a guest line with two stamps removed init's report line and a report the guest's command printed won.

Changed from the plan, during the wave:

- D1: a record ends at the first line end after its start in the raw text, or at the console's end; a record prefix inside a record is part of it. One pass, linear in the console's length: a 1 MiB line of stamps cleans in 10 ms (over 3 s before round 2). The nested acceptance case is `a_stamp_inside_a_kernel_record_is_part_of_it`.
- The `console` API is `without_kernel_records`, `Cleaned::text`, `Cleaned::segments` (`Segment { cleaned, raw, len }`) and `Cleaned::raw_offset`.
- The Firecracker case sits in `crates/spindle-firecracker/src/lib.rs`'s test module.
- Outside the story's scope list, because the docs follow the code: the `spindle-target` row of `AGENTS.md`.
