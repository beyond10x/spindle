---
format: aep.planning-md/3
id: review-result:wave57-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
unit: wave 57 U2 story:ci-downloads-retry-every-error, unit commit a7b4f2384 (cases at f88a55327 on adv/w57-curl)
verdict: NEEDS-CHANGE (the unit's retry case fails on the Gate job's curl 8.5; three red guard cases)
cases: executed 15→21 (check-downloads.sh test), 24→25 (firecracker-fetch.test.sh), red 4
origin: introduced 6 / pre-existing 0 / undecided 0
wrote-outside-worktree: 14 paths, all in the assigned scratch directory (part 6)
needs-coordinator: whether the guard's blind spots (F2, F3) and its false refusal (F4) are fixed in this unit or drafted out; the contract's D3 line "the runners' curl 8.5 and 8.7 are not checked: the case runs on the gate's host" is wrong (F1)

## 1. Diff (`git --no-pager diff --stat a7b4f2384 f88a55327`)

```
 scripts/check-downloads.sh        | 49 +++++++++++++++++++++++++++++++++++++++
 scripts/firecracker-fetch.test.sh | 35 ++++++++++++++++++++++++++++
 2 files changed, 84 insertions(+)
```

Both paths are test files. In `scripts/check-downloads.sh` only its test mode changed (lines
246-294, inside `if [ "${1:-}" = test ]`). The check logic (`scan`, `files`, `check`) is unchanged.

## 2. Cases added

First runs, the new cases alone. Each ran on a scratch root that holds copies of `.github/workflows/`
and `scripts/*.sh`. The scratch `check-downloads.sh` keeps lines 1-216 (setup), 246-294 (my
cases) and 323-end (summary) only. The scratch `firecracker-fetch.test.sh` keeps its setup, the
helpers `release` and `adv_pins`, the unit's retry case and my case. Every case ran under `slot sh`.

`check-downloads.sh test`, my 6 cases alone: exit 1, 0.21 s.

```
check-downloads: FAIL: case adversary_a_second_curl_on_one_line_is_read: the check passed a copy with a fault in scripts/within.sh: check-downloads: 21 curl invocations in 15 files carry --fail --retry 5 --retry-all-errors --retry-max-time 120; 5 probes judge their status themselves
check-downloads: FAIL: case adversary_curl_after_a_prefix_is_read: the check passed a copy with a fault in scripts/within.sh: check-downloads: 19 curl invocations in 15 files carry --fail --retry 5 --retry-all-errors --retry-max-time 120; 5 probes judge their status themselves
check-downloads: FAIL: case adversary_a_line_that_only_names_curl_passes: a comment and an echo that name the command are refused: check-downloads: scripts/within.sh:65: this curl lacks --fail --retry 5 --retry-all-errors --retry-max-time 120
check-downloads: scripts/within.sh:66: this curl lacks --fail --retry 5 --retry-all-errors --retry-max-time 120
check-downloads: each curl download carries on its own line: --fail --retry 5 --retry-all-errors --retry-max-time 120
check-downloads: 3 of 6 case(s) failed
```

`firecracker-fetch.test.sh`, the retry case and my case alone: exit 1, 32.2 s. The unit's retry
case passed. Output shortened: the scratch path is cut, and the six `curl: (37)` lines are shown
once.

```
firecracker-fetch-test: FAIL: adversary_the_retry_case_holds_on_the_runners_curl: on curl 8.5's trace wording the source never appeared and the fetch failed after 32 s: curl: (37) Couldn't open file .../retry-runner-curl/firecracker-v9.9.9-x86_64.tgz
[... 5 more identical curl: (37) lines, one per attempt ...]
firecracker-fetch: .../retry-runner-curl/out/firecracker-v9.9.9-x86_64.tgz: the download of file://.../retry-runner-curl/firecracker-v9.9.9-x86_64.tgz failed
...; trace: == Info: Couldn't open file .../retry-runner-curl/firecracker-v9.9.9-x86_64.tgz
firecracker-fetch-test: 1 of 2 case(s) failed
```

The cases:

1. `adversary_the_retry_case_holds_on_the_runners_curl` (`scripts/firecracker-fetch.test.sh:411-445`).
   - It copies the unit's wrapper from `$work/retry/bin/curl`, and sets `REAL_CURL` to a shim.
   - The shim runs the real curl and rewrites its stderr line by line (awk with `fflush`). An info
     line `* ` becomes `== Info: `, and `Could not open file` becomes `Couldn't open file`. That is
     how curl 8.10.1 and older write `--trace-ascii`:
     - `src/tool_cb_dbg.c:217`: `"%s%s== Info: %.*s"`;
     - `lib/file.c:254`: `"Couldn't open file %s"`.
   - Read in the curl 8.10.1 source that curl-sys 0.4.77 bundles in the local cargo registry.
     8.22 has `* ` (`tool_cb_dbg.c:253`) and `Could not open file` (`file.c:280`).
   - It asserts that the fetch exits 0 and that `firecracker` is the release's binary.
   - **RED now**: after 31-32 s, after all six attempts.
2. `adversary_a_curl_without_fail_alone_is_refused` (`scripts/check-downloads.sh:250`).
   `ci.yml`'s first task download without `--fail` only. **GREEN now**. It catches mutant M1.
3. `adversary_curl_after_every_listed_position_is_read` (`:253`). Fourteen lines added to a copy of
   `scripts/within.sh`, each without `--retry-all-errors`. Each puts curl after one position: `do`,
   `else`, `elif`, `until`, `time`, `exec`, `command`, `|`, `&&`, `||`, `&`, `{`, `(` and a
   backtick. **GREEN now**. It catches M2 and M3.
4. `adversary_a_download_with_max_time_alone_is_refused` (`:269`). Two lines are refused:
   `--max-time 300` with no `--write-out`, and `--max-time 5` with `--write-out
   '%{size_download}'`. **GREEN now**. It catches M4.
5. `adversary_a_second_curl_on_one_line_is_read` (`:273`). Each line has a first call with the full
   flag set and a second call with `--fail` only:
   - `a && b`;
   - `if ! a; then b; fi`, the shape of a fallback mirror.

   **RED now**.
6. `adversary_curl_after_a_prefix_is_read` (`:277`). Six lines, each `--fail` only, behind
   `GH_TOKEN=x`, `sudo`, `env`, `timeout 60`, `| xargs` or `/usr/bin/`. **RED now**: none of the
   six is named. The check counts 19 invocations, the tree's own.
7. `adversary_a_line_that_only_names_curl_passes` (`:286`). It adds the comment `# Fetch the pins
   (curl retries on any error).` and the line `echo "the download failed; curl said no" >&2`, and
   expects the check to pass. **RED now**: both lines are refused as invocations.

Every case writes curl from `$c`, as the unit's cases do. The unit's
`this_script_holds_no_invocation` case still passes. No case makes a network request: the sources
are `file://` or text the check reads without running it.

## 3. Suite, run after the cases existed

`slot --timeout 10m task check:every_download_retries_every_error` exited 201 (task exit 1) after 6 s:

```
check-downloads: 19 curl invocations in 15 files carry --fail --retry 5 --retry-all-errors --retry-max-time 120; 5 probes judge their status themselves
task: [check:every_download_retries_every_error] sh scripts/check-downloads.sh test
check-downloads: FAIL: case adversary_a_second_curl_on_one_line_is_read: the check passed a copy with a fault in scripts/within.sh: ...
check-downloads: FAIL: case adversary_curl_after_a_prefix_is_read: the check passed a copy with a fault in scripts/within.sh: ...
check-downloads: FAIL: case adversary_a_line_that_only_names_curl_passes: a comment and an echo that name the command are refused: check-downloads: scripts/within.sh:65: ...
check-downloads: 3 of 21 case(s) failed
task: Failed to run task "check:every_download_retries_every_error": exit status 1
```

`slot task check:the_firecracker_fetch_checks_its_pins` exited 201 (task exit 1) after 38 s:

```
firecracker-fetch-test: FAIL: adversary_the_retry_case_holds_on_the_runners_curl: on curl 8.5's trace wording the source never appeared and the fetch failed after 31 s: ...
firecracker-fetch-test: 1 of 25 case(s) failed
task: Failed to run task "check:the_firecracker_fetch_checks_its_pins": exit status 1
```

Before counts, from runs with my cases left out:
- the unit's test mode (my lines 246-294 removed) passed: `check-downloads: 15 cases passed`;
- the fetch test as committed at a7b4f2384: `firecracker-fetch-test: 24 cases passed`, in 1.9 s.

Case 1 takes 31 s while it is red, under the 60 s bound. Once the wrapper is fixed it should take
about 1 s, as the unit's retry case does.

Mutants of the check, on scratch copies (`mutants.sh`). The unit's 15 cases miss all four:

| mutant | change | unit's 15 cases | with my cases |
|---|---|---|---|
| M1 | the `--fail` requirement deleted (`:78`) | 15 passed | red: case 2 |
| M2 | shell words reduced to `if ! then while` | 15 passed | red: case 3, lines 65-71 |
| M3 | separator test `[;\|&({`]$` reduced to `[;(]$` (`:42`) | 15 passed | red: case 3, lines 72-76 and 78 |
| M4 | the probe exempt on `--max-time` alone | 15 passed | red: case 4 |
| M5 | `--retry` value `== "5"` became `~ /^5/` | red: `adversary_retry_fifty_is_refused` | not run |

Acceptance probe: the unit's `check` on a `git archive` of the base 4c1832546 names exactly the 19
lines of Why § 2, and no `release-linux-binary.sh` probe (`base-check.log`). On the base fetch
script, the unit's retry case is red at once (exit 37, no retry), and on a7b4f2384 it is green in
about 1 s. So with the local curl 8.22 it tells the two flag sets apart as claimed.

## 4. Findings (they cover a7b4f2384)

| # | file:line | verdict | origin | finding | what reaches it |
|---|---|---|---|---|---|
| F1 | scripts/firecracker-fetch.test.sh:385 | NEEDS-CHANGE | introduced | The wrapper waits for a trace line `^\* Could not open file`. That is curl 8.22's text. curl 8.10.1 and older write `== Info: Couldn't open file` (case 1, red). On those the source never appears, all six attempts fail, and the case fails after 31 s. The attempt count at `:404` reads the same text. The contract's D3 says the runners' curl "is not checked: the case runs on the gate's host". That is wrong: ci.yml's `Gate` job runs `task check` on ubuntu-24.04 (`ci.yml:22`, `:136`), and `task check` runs this test (`Taskfile.yml:24`). Fix: match both forms, e.g. `grep -Eq '^(\* \|== Info: )Could(n.t\| not) open file'`, in the wrapper and in the attempt count. Severity: blocker. | The required `Gate` job of this unit's own pull request, on ubuntu-24.04 (curl 8.5). Inferred: the job's curl is the image's, as the story's Why § 3 also infers. The 8.10.1 source was read; 8.5 is older. |
| F2 | scripts/check-downloads.sh:59 | NEEDS-CHANGE | introduced | The flags are read from the whole line once any invocation is found (`:51`). A line whose first call carries the flag set passes a second call without it: `a && b`, and `if ! a; then mirror; fi` (case 5, red). Fix: read the flags of each invocation only up to the next `;`, `\|`, `&` or `)` that ends it. Severity: warning. | Nothing in the tree today. A fallback mirror or a second download on one line is the kind of edit the guard exists for (Why § 5). |
| F3 | scripts/check-downloads.sh:34 | NEEDS-CHANGE | introduced | An invocation is seen only at the listed positions. A curl behind an assignment (`GH_TOKEN=x curl`), `sudo`, `env`, `timeout 60`, `xargs` or a path (`/usr/bin/curl`) is not read, so its download need not retry (case 6, red; all six missed). Fix: also strip leading `NAME=value` words, add `sudo env timeout nice nohup xargs` (with their option words) to the words before a command, and match `(^\|/)curl` as the command word. Severity: warning. | Nothing in the tree today. `sudo curl` and `TOKEN=… curl` are common shapes of a CI install step, and D2 lists only the positions it chose. |
| F4 | scripts/check-downloads.sh:42 | CONFIRMED | introduced | The rule reads the text and does not know about comments or quotes. A comment with `(curl` and a string with `; curl` are refused as downloads without retry (case 7, red). The word ends the comment, and `pre ~ /[;\|&({\`]$/` matches the character before it. Fix: drop the text from the first unquoted `#` that starts a word before the scan, or accept the false refusal and say so in the header. Severity: note. | Nothing in the tree today. A comment that explains a download in parentheses is a plausible next edit. The refusal is loud, never silent. |
| F5 | scripts/check-downloads.sh:42 | CONFIRMED | introduced | The unit's test mode does not catch four mutants of the check: the `--fail` requirement deleted (M1), seven of the eleven shell words dropped (M2), `\|`, `&`, `{` and the backtick dropped (M3), and the probe exempt on `--max-time` alone (M4). Each leaves the 15 cases green (run). Fix: adopt cases 2, 3 and 4, which catch all four and are green now. Severity: note. | Any later edit of the check that drops one of these lines. |
| F6 | CHANGELOG.md:36 | CONFIRMED | introduced | The entry says `--retry 3` "retried only a timeout and HTTP 408, 429 and 5xx". curl retries 500, 502, 503 and 504 of the 5xx answers (and 522 and 524 from some version on; curl 8.22 `src/tool_operate.c:469-476`), not 501 or 505. The story and AGENTS.md say "HTTP 408, 429, 500, 502, 503 and 504" or name no codes. Fix: "408, 429, 500, 502, 503 and 504". Severity: note. | A reader of the release notes. |
| F7 | scripts/check-downloads.sh:101 | INFEASIBLE | introduced | `files` reads only `.github/workflows/*.y{a,}ml` and `scripts/*.sh`. It does not read a composite action under `.github/actions/`, a script in a subdirectory of `scripts/`, a `cmds:` line of `Taskfile.yml`, or a download made with `wget`. Not made into cases: the tree has none of these today (`git grep -w curl`, `wget`), and D2 scopes the check to the two globs on purpose. Severity: note. | Nothing found. |

## 5. Attacked and not broken

- Acceptance on the base: the check names exactly the 19 lines and no probe; on a7b4f2384 it passes
  with 19 invocations and 5 probes.
- The retry case's own claim, with curl 8.22: it is red on the base fetch script (exit 37, no
  retry) and green on the new one in about 1 s. The trace goes to stderr (`%`), and the race
  window is the 1 s retry wait.
- A continuation-line split (`curl \` with the flags on the next line) is refused, the unit's case.
  A curl at the start of a continuation line is read at line start.
- `--retry 50`, `--retry-max-time 1200`, a second `--retry 3` and `--retry 5\` (a trailing
  backslash) are handled.
- `--retry=5`: curl 8.22 accepts it, and the check refuses it, a false refusal on the safe side.
  `--` followed by `--retry-all-errors` passes the check, but curl then reads the flag as a URL and
  the step fails at once (exit 6, probed). It is not a silent pass.
- The self-scan: my cases write curl from `$c`, and `this_script_holds_no_invocation` stays green.
- The worst case of 31 s of waits, bounded by `--retry-max-time 120`, against job timeouts of 15-60
  min (`ci.yml:23`, `:159`, `:253`, `:338`; `release.yml` `timeout-minutes`). It fits.
- No other curl exists in the tree outside the 19 calls, the 5 probes and test stubs. There is no
  `wget` and no `.github/actions/`.
- Documents: the AGENTS.md § Gate sentence, both task `desc` lines and the header of
  `check-downloads.sh` match the code, apart from F6.

## 6. Paths written outside the worktree

All are under `<local path>`:

- `U2-r1.md`, this report;
- `u2/alone-check.sh`, `u2/alone-fetch.sh`, `u2/mutants.sh`, `u2/base-and-before.sh`: scripts;
- `u2/alone-check.log`, `u2/alone-fetch.log`, `u2/alone-fetch-base.log`, `u2/mutants.log`,
  `u2/suite-check.log`, `u2/suite-fetch.log`, `u2/base-check.log`: logs;
- `u2/base-firecracker-fetch.sh`, the base fetch script;
- `u2/commit-msg.txt`, the commit message;
- `u2/alone-root/`, `u2/alone-fetch-root/`, `u2/mutant-root/`, `u2/base-root/` and
  `u2/before-root/`: scratch roots, all deleted.

The suites ran on build node the build node through slot's sync of the worktree. The return sync brought
back nothing.

## 7. Findings block

```findings
[
  {"file": "scripts/firecracker-fetch.test.sh", "line": 385, "category": "acceptance", "severity": "blocker", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "the retry case's wrapper waits for curl 8.22's trace text '* Could not open file', which curl 8.5 on the Gate job's ubuntu-24.04 writes as '== Info: Couldn't open file', so the source never appears and task check fails on CI after 31 s"},
  {"file": "scripts/check-downloads.sh", "line": 59, "category": "boundary", "severity": "warning", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "flags are read from the whole line, so a second curl on a line whose first call carries the flag set passes without retrying"},
  {"file": "scripts/check-downloads.sh", "line": 34, "category": "boundary", "severity": "warning", "verdict": "NEEDS-CHANGE", "origin": "introduced", "message": "a curl behind an assignment, sudo, env, timeout, xargs or an absolute path is not read as an invocation, so its download need not retry"},
  {"file": "scripts/check-downloads.sh", "line": 42, "category": "boundary", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "a comment with '(curl' or an echo with '; curl' is refused as a download without retry"},
  {"file": "scripts/check-downloads.sh", "line": 42, "category": "mutant", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "the unit's test mode does not catch dropping the --fail requirement, seven shell words, four separators, or the write-out condition of the probe exemption"},
  {"file": "CHANGELOG.md", "line": 36, "category": "contract-drift", "severity": "note", "verdict": "CONFIRMED", "origin": "introduced", "message": "the entry says --retry retried HTTP 5xx, but curl retries only 500, 502, 503 and 504 of them"},
  {"file": "scripts/check-downloads.sh", "line": 101, "category": "judgement", "severity": "note", "verdict": "INFEASIBLE", "origin": "introduced", "message": "the check reads no composite action, subdirectory script, Taskfile cmds line or wget call, none of which exists in the tree today"}
]
```
