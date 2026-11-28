---
format: aep.planning-md/3
id: review-result:wave35-adversary-U1-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 35 U1
relations:
- reviews: story:link-bound-setting
revision: 1
---
unit: story:link-bound-setting, findings cover branch `unit/w35-link-bound` at 0e7116441 (unit head 6dbdb52de plus my test commit)
verdict: CONFIRMED (two holes in the unit's tests, closed by kept tests; the code itself is not broken)
cases: executed 754→760, red 0
origin: introduced 2 / pre-existing 0 / undecided 0
wrote-outside-worktree: 7 paths (part 6)
needs-coordinator: none

**1. `git --no-pager diff --stat 6dbdb52de HEAD`**
```
 .../tests/spindle-cli/adversary_w35_u1.rs          | 314 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 2 files changed, 315 insertions(+)
```
Only test files. Committed as 0e7116441 with `b10x-gates bot -- commit`. The privacy grep printed nothing.

**2. Cases added**, in `<local path>`. All are green now and were green on their first run, so there is no red output to quote. They are kept as probes that prove each property.
- `the_setting_alone_sets_the_bound`: with only `SPINDLE_SETTING_LINK_WITHIN=1` set (the path a placement setting takes), the process exits with code 1, naming the table and `within 1s`. Took 1.08 s.
- `the_flag_wins_over_the_setting`: with the setting at 600 and the flag at 1, the bound is 1 s. Took 1.09 s.
- `a_peer_that_listens_and_never_links_ends_the_process_within_the_bound`: the table is a bare socket that never says hello. The process exits 1 with `has no link from rally-table … within 1s`. This is the link phase, which no test of the unit covers. Took 1.09 s.
- `one_bound_covers_reaching_the_peer_and_its_link`: with a bound of 2 s, the table starts listening 1.2 s late. The process must end less than 2.9 s after it printed its listening line. This checks the help's "one bound covers both". Took 2.11 s.
- `the_launcher_hands_link_within_to_the_variable_play_reads`: the variable that `launch_variables` makes from the setting `link_within` is the same one clap reads (`get_env`). Took 0.02 s.
- `play_help_names_the_flag_its_setting_and_the_one_bound`: `play --help` contains `--link-within <SECONDS>`, `SPINDLE_SETTING_LINK_WITHIN`, `[default: 30]` and `One bound`, and no longer says `up to 30 s more`. Took 0.03 s.

First run, this module alone: `SLOT_TIMEOUT=20m cargo nextest run --locked -p spindle-cli --test spindle-cli -E 'test(~adversary_w35_u1::)'` → `6 tests run: 6 passed, 859 skipped`, exit 0.

Mutant probes ran in a separate managed worktree (`spindle-w35-u1-adv-mutant`, now finished). The filter was `test(~processes) or test(/^play::/) or test(~adversary_w35_u1::)`, which selects 28 tests, 22 of them the unit's own:
- **Mutant A**, `component.rs:172`: `if late()` becomes `if false && late()`, so the link phase ignores the bound. Result: `28 tests run: 26 passed, 2 failed`. Every test of the unit passed. `a_peer_that_listens_and_never_links…` failed (10.0 s), and so did `one_bound_covers…` (11.3 s).
- **Mutant B**, `component.rs:164`: the link phase gets a new deadline of its own. Result: `28 tests run: 27 passed, 1 failed`. Only `one_bound_covers…` failed, with `ended 3.207499463s after listening, over the one bound of 2 s`.

**3. Suite run** (after the cases existed): `SLOT_TIMEOUT=20m cargo nextest run --locked -p spindle-cli --no-fail-fast` → `760 tests run: 760 passed, 115 skipped`, step 27.5 s, exit 0. The "before" count of 754 is 760 minus my 6 cases; I did not make a second run with them deselected. Also: `cargo clippy --locked -p spindle-cli --all-targets -- -D warnings` exit 0, and `cargo fmt -p spindle-cli --check` exit 0 after I formatted my own file with `slot --fetch`. The unit's never-listens test took 1.04 s, inside its 3 s target.

**4. Findings** (tree 0e7116441). Both are now covered by my kept tests, so no code change is needed.
- `crates/spindle-cli/src/component.rs:172`, mutant, CONFIRMED, introduced. If the link phase ignored the bound, every test of the unit would stay green. What reaches it: a peer that listens but never links, with any `--link-within` setting. Before this unit the bound was a fixed 30 s and could not be tested quickly.
- `crates/spindle-cli/src/component.rs:146`, mutant, CONFIRMED, introduced. If each phase had its own deadline, every test of the unit would stay green, while the new help text says one bound covers both. What reaches it: a peer that starts listening late and then never links.

**5. Attacked and could not break**
- The 30 s default and the minimum of 1 (the clap range refuses 0).
- `u64::MAX` (the overflow check sets no deadline).
- The duration printed in the message (`1s` and `2s` as the tests expect).
- Whether a setting reaches the process (the launcher's variable name matches the one clap reads).
- The flag winning over the setting.
- The help text and `cli.md` matching the acceptance wording.
- The connect-phase bound, which the unit's own test covers.

**6. Paths written outside the worktree**
- `<local path>` (created), holding:
  - `run1.log`
  - `mutA.log`
  - `mutB.log`
  - `lint.log`
  - `suite.log`
  - `commit-msg.txt`
- Managed worktree `<local path>`: cleaned and marked finished with `worktree finish`, not removed.

**7.**
```findings
- file: crates/spindle-cli/src/component.rs
  line: 172
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: the link-phase bound check can be disabled with every test of the unit green; adversary_w35_u1 now kills that mutant
- file: crates/spindle-cli/src/component.rs
  line: 146
  category: mutant
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: a second deadline for the link phase, contradicting the help's one bound for both, passes every test of the unit; one_bound_covers_reaching_the_peer_and_its_link now kills it
```
