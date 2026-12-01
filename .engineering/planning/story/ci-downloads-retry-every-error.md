---
format: aep.planning-md/3
id: story:ci-downloads-retry-every-error
kind: story
status: implemented
title: Every pinned download of CI and the release workflow retries on any error
relations:
- serves: vision:spindle
- decomposes: epic:kpi-ratchet
- informed_by: story:kpi-sampled-band-holds-runner-spread
- informed_by: story:firecracker-vm-cases-measured
scope:
- confidence: cited
  path: .github/workflows/ci.yml
- confidence: cited
  path: .github/workflows/release.yml
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: scripts/check-downloads.sh
- confidence: cited
  path: scripts/firecracker-fetch.sh
- confidence: cited
  path: scripts/firecracker-fetch.test.sh
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-12-01T15:34:00Z", actor: "human:operator", revision: 3, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-12-01T15:34:00Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-12-01T17:29:57Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":2,"review_outcome":8}}}
---
## Outcome

Every `curl` download in `.github/workflows/` and `scripts/` retries on any error, a non-standard
HTTP answer such as 618 included, a bounded number of times and within a bounded time. The flag set
is one line, the same in all 19 calls (D1):

```text
curl --fail --silent --show-error --location --retry 5 --retry-all-errors --retry-max-time 120
```

Nothing else in those steps changes. Each download is still checked against its pinned sha256
after curl ends.

A check in `task check` holds the flag set (D2). A new script, `scripts/check-downloads.sh`, has
two modes. `check` fails naming `path:line` for each `curl` invocation in `.github/workflows/*.yml`
or `scripts/*.sh` that lacks one of the flags on its own line. `test` runs that check on copies of
the tree with one fault each.

`scripts/firecracker-fetch.test.sh` gains one case (D3). It runs the real curl, as the fetch script
calls it, on a `file://` source that is missing at the first attempt. The case shows that the
script's flags retry an error curl's plain `--retry` does not retry. It makes no network request.

No ruleset, required check, job or gates policy changes. The Firecracker VM job still runs its
test step after a failed fetch (`AGENTS.md:147-149`).

Relations: `serves vision:spindle`, `decomposes epic:kpi-ratchet` (D5),
`informed_by story:kpi-sampled-band-holds-runner-spread` (the rule: a gate that fails on runner
spread is fixed in its measure, not by a re-run, `:133`), `informed_by
story:firecracker-vm-cases-measured` (the fetch script and its test). Every line reference is read
at 5e8eac381 (`wave/57`).

## Why

The repository's rule: a gate that fails on runner spread or an external hiccup is a defect. It is
fixed in the measure, not by a re-run habit. A timeout raise or a shard is not a fix.

### 1. The two failures, 2026-12-01

The run numbers and log lines below are as the operator reported them. They are not re-read here,
because a read of the CI logs is a network request.

- `release.yml`, run 46655737344, tag 0.49.0. The job "Build x86_64-unknown-linux-gnu" failed in its
  step "Install zig and cargo-zigbuild" with `curl: (22) The requested URL returned error: 618`, on
  the zig download (`release.yml:293-294`). The tag had 0 assets until the failed job was re-run.
- `ci.yml`, run 46672816339, release pull request 156. In the job "Firecracker VM",
  `sh scripts/firecracker-fetch.sh scripts/firecracker-pins target/firecracker` got the same
  `curl: (22) ... 618` (`scripts/firecracker-fetch.sh:98`). `check:vm` then ran on, by design
  (`Taskfile.yml:333-342`, `ignore_error: true` at `:337-338`), and 20+ Firecracker cases failed
  naming the missing files. The job was green on a re-run.

### 2. Why `--retry 3` did not retry

Every download runs `curl --fail --silent --show-error --location --retry 3`, cited:

- `.github/workflows/ci.yml`: `:52`, `:67`, `:82`, `:96`, `:111` (job `check`), `:182`, `:197`
  (`postgres`), `:295`, `:310` (`macos`, `macos-15`), `:362`, `:377` (`firecracker`);
- `.github/workflows/release.yml`: `:258` (`build`, all five rows, two on `macos-15` and
  `macos-15-intel`, `:205-220`), `:293`, `:295` (`build`, the three linux rows), `:443` (`sbom`),
  `:929` (`image-manifest`), `:1027` (`sign`), `:1110` (`publish`);
- `scripts/firecracker-fetch.sh:98`.

curl's `--retry` retries only what curl calls transient: a timeout, and HTTP 408, 429, 500, 502,
503 and 504. A 618 is none of these. With `--fail` it ends the transfer with exit 22 and no retry,
so the three retries never ran. `--retry-all-errors` (curl 7.71.0 or later) makes every error
retryable, an HTTP answer under `--fail` included.

The other `curl` calls in the tree are not downloads. `scripts/release-linux-binary.sh:351`,
`:358`, `:361`, `:364` and `:366` probe the image on the runner's loopback. Each has
`--max-time 5` and `--write-out '%{http_code}'`, and judges the status itself. `pages.yml`,
`b10x-docs-site.yml` and `shared-gates.yml` hold no `curl`.

### 3. What the runners' curl accepts

Inferred, not read: the tree does not record a runner image's curl version.

- `ubuntu-24.04` and `ubuntu-24.04-arm` ship curl 8.5.
- `macos-15` and `macos-15-intel` ship curl 8.7 as `/usr/bin/curl`.

All are above 7.71.0. curl exits 2 at once on an option it does not know. So this change's own
pull request proves it on every runner that runs a changed step there:

- `ci.yml`'s four jobs;
- `release.yml`'s `build` matrix (five rows, both macOS images among them) and `sbom`. A pull
  request that changes `release.yml` runs them (`release.yml:18-24`, `AGENTS.md:341-344`).

`image-manifest`, `sign` and `publish` run on no pull request (`release.yml:858`, `:962`, `:1086`).
They run on `ubuntu-24.04`, the image of `sbom`.

### 4. What the retries cost

Without `--retry-delay`, curl waits 1 s before the first retry and doubles the wait each time. Five
retries wait 1 + 2 + 4 + 8 + 16 = 31 s in all, against 7 s for three. `--retry-max-time 120` starts
no retry after 120 s. That bounds a slow sequence, though not a single transfer that hangs (no
`--max-time` is added; Scope, not in this story).

A pin with a wrong URL (a 404) is now tried six times before it fails. Its waits add the same 31 s.

Before a retry, curl empties the `--output` file. So a partial transfer is not appended to, and the
sha256 check after curl is unchanged.

The two runs do not say how long the host answered 618. Inferred: a re-run of the job, minutes
later, passed both times. Whether 31 s of waits outlasts such an episode is not shown by them.

### 5. Why a guard

The 19 calls were copied from each other, the flag set included. A new install step copied from
the old text would bring back `--retry 3` alone. The repository's other gate scripts each carry a
self-test of both sides (`scripts/check-postgres-options.sh:1-12`, `:201`; `changed-paths.sh test`,
`Taskfile.yml:60-64`).

## Decisions

- D1 (default A): the flag set.
  - A (default): `--retry 5 --retry-all-errors --retry-max-time 120` added to the existing
    `--fail --silent --show-error --location`, the old `--retry 3` replaced, in all 19 calls. Five
    retries spread over 31 s instead of three over 7 s (Why § 4). The cap of 120 s keeps a step's
    worst case bounded.
  - B: `--retry-all-errors` beside the old `--retry 3`. This is the smallest change, but it waits
    7 s in all.
  - C: a retry loop in sh in a helper under `scripts/` that every install step calls. It works with
    any curl, but each step would then depend on the checked-out tree, and it is more code than one
    flag that every runner's curl has.
  - D: `--retry-connrefused`. It does not retry an HTTP answer, so a 618 still fails.
- D2 (default A): one guard for every call.
  - A (default): `scripts/check-downloads.sh` (POSIX sh, no Python), with `check [<root>]` and
    `test` modes like `check-postgres-options.sh`. A new task,
    `check:every_download_retries_every_error`, runs both, and `task check` calls it beside
    `check:the_firecracker_fetch_checks_its_pins` (`Taskfile.yml:24`).
    - The check reads every `*.yml` under `.github/workflows/` and every `scripts/*.sh` that is not
      a test (`*.test.sh`, `*adversary*`). It does not read `scripts/check-downloads.sh`, which it
      skips by name: that file downloads nothing, and its test mode holds fault lines. Its test
      mode also writes each fault line from a variable (`c=curl`, then `"x=\$($c --fail ..."`), so
      no line of the file is an invocation by the rule below.
    - A `curl` invocation is the word `curl` at the start of a command. That is one of these:
      - line start, after leading blanks;
      - after `$(`, `|`, `&&`, `||` or `;`;
      - after the shell words `if`, `!`, `then`, `else`, `elif`, `do`, `while`, `until`, `time`,
        `exec` or `command`, alone or in a row, as `firecracker-fetch.sh:98` reads `if ! curl`.
    - Each invocation carries, on its own line, these words, each a whole word with its value
      exact: `--fail`, `--retry 5`, `--retry-all-errors` and `--retry-max-time 120`. A value is
      whole when a blank, a `\` or the line's end follows it. So `--retry 50` and
      `--retry-max-time 1200` are refused.
    - Exempt: a probe that carries both `--write-out '%{http_code}'` and `--max-time`, which judges
      the status itself (Why § 2).
    - It fails naming `path:line` for each other invocation.
    - The test mode's copy of the tree holds only the files the check reads: the workflows and the
      non-test `scripts/*.sh`. They go under `target/check-downloads/<case>/`, as
      `check-postgres-options.sh` copies only its two files (`:178-183`). Nothing else is copied,
      `target/` included.
  - B: rows in `scripts/gate-scripts.adversary-test.sh`. That file is the adversary's cases of
    `changed-paths.sh` and `within.sh` (`:1-3`). A check of this tree with its own self-test is the
    shape of the other gate scripts.
  - C: no guard, the 19 lines changed only. The next copied install step would regress unseen.
- D3 (default A): what `firecracker-fetch.test.sh` shows.
  - A (default): the guard, and one case that the script's flags retry. The case
    `a_source_missing_at_the_first_attempt_is_fetched_on_a_retry` works as follows.
    - The test puts a `curl` wrapper first on `PATH`. The wrapper runs the real curl, found before
      `PATH` changed, with the script's arguments unchanged plus `--trace-ascii <file>`.
    - The wrapper creates the `file://` source only once that trace records the first attempt's
      failure.
    - A `file://` source cannot answer 618. Its missing file is curl's exit 37, which `--retry`
      alone does not retry either, so the case tells the two flag sets apart the same way.
    - The source appears only after a failed attempt, so the case is red before the change whatever
      the runner's load.
    - Confirmed by the acceptance critic with curl 8.22: with `--retry-all-errors`, curl retries a
      missing `file://` source. On each attempt it writes `* Could not open file` to
      `--trace-ascii`. The wrapper waits for the first such line. The runners' curl 8.5 and 8.7
      are not checked: the case runs on the gate's host, and the CI run covers the runners
      (Acceptance).
  - B: the guard alone. It holds the text of the flags, not that the script's curl retries.
  - C: a loopback HTTP server that answers 618. The sh test has no server program it can rely on (no
    Python; `nc` and busybox differ per host), and a Rust server would be a test outside the gate
    scripts for one flag.
- D4 (default A): rows in the existing path classification and the gate-scripts adversary.
  - A (default): none.
    - `changed-paths.sh` already classifies `.github/workflows/` and `scripts/` as code
      (`class_of`, `:19-34`; its cases `:126-127`), so this change's pull request runs every job.
    - `gate-scripts.adversary-test.sh` reads the macOS install steps by their `shasum` lines
      (`:314-324`), not their `curl` lines.
    - `release-linux-binary.adversary-test.sh`'s curl stub ignores every flag but `--output`
      (`:1539-1549`).
    - The three `Install cosign` steps must stay one text (`:1510-1512`), so all three change
      alike.
  - B: a row in `changed-paths.sh` for the new script. It adds nothing: the script is code by the
    rule for any other path.
- D5 (A, decided by the coordinator in round 1): the epic.
  - A (taken): `decomposes epic:kpi-ratchet`. It is the epic the CI and gate defects of the last
    waves decompose: `story:postgres-lane-lease-case-headroom`,
    `story:kpi-sampled-band-holds-runner-spread`, `story:macos-lanes-within-budget`,
    `story:test-step-headroom`. Its Outcome holds each required CI job's wall time
    (`epic/kpi-ratchet.md:46-47`). The fit is loose: neither failed job is a required check (the
    Firecracker VM job is not, `AGENTS.md:135-136`), and no figure moves.
  - B: no epic, as `story:postgres-lane-margin-ci`, `story:slow-peer-link-flake` and
    `story:firecracker-vm-cases-measured` have none.
- D6 (decided by the coordinator in round 1): where it is delivered. It joins wave 57 as U2,
  beside `story:component-process-observe` (U1). `approval-record:wave57-approval` decides U1, and
  this unit is added to the wave. The two units share no file but `AGENTS.md` and `CHANGELOG.md`,
  in different hunks (Scope).

## Acceptance

No case makes a network request or a model call. Each ends within 60 s. Each new check is timed,
and any over 5 s is named with its time. No new test goes into a crate's test binary, so
`test.workspace.tests` in `kpi/baseline/test.json` does not move.

- `scripts/check-downloads.sh check` on a checkout of the base commit 5e8eac381 fails. It names the
  19 lines of Why § 2, each as `path:line`, and none of `release-linux-binary.sh`'s five probes. On
  the change's tree it passes. Before the change the script does not exist.
- `scripts/check-downloads.sh check` on the change's tree does not name any line of
  `scripts/check-downloads.sh`: the script skips itself, and its fault lines are written from a
  variable (D2 A).
- `scripts/check-downloads.sh test`: each case is a copy, under `target/check-downloads/<case>/`,
  of the files the check reads, with one fault. The copy is refused naming its `path:line`, and the
  unchanged copy passes:
  - `adversary_a_workflow_curl_without_retry_all_errors`: `ci.yml:67` without
    `--retry-all-errors`;
  - `adversary_a_script_curl_without_retry_max_time`: `firecracker-fetch.sh:98` without
    `--retry-max-time 120`;
  - `adversary_retry_three_is_refused`: one `release.yml` call with `--retry 3`;
  - `adversary_retry_fifty_is_refused`: one `ci.yml` call with `--retry 50`;
  - `adversary_retry_max_time_1200_is_refused`: one `ci.yml` call with `--retry-max-time 1200`;
  - `adversary_curl_after_a_shell_word_is_read`: `if ! curl`, `while curl` and `then curl` lines
    without `--retry-all-errors` added to a copy of a script, each named;
  - `adversary_a_new_workflow_file_is_read`: a `curl` with `--retry 3` added to a copy of
    `pages.yml`;
  - `adversary_flags_on_a_continuation_line_are_refused`: one call's retry flags moved to the line
    after its `\`;
  - `adversary_curl_in_a_command_substitution_is_read`: `x=$(curl --fail -o f URL)` added to a copy
    of a script;
  - `adversary_a_probe_without_max_time_is_refused`: one of `release-linux-binary.sh`'s probes
    without `--max-time`;
  - `the_probes_pass`: the five probes as they are.
- `firecracker-fetch.test.sh` `a_source_missing_at_the_first_attempt_is_fetched_on_a_retry` (D3 A).
  - The fetch exits 0.
  - `firecracker` is the release's binary.
  - The trace holds at least two attempts at the source.
  - Before the change, the fetch exits 1 with `the download of ... failed` after one attempt.
- Every existing case still passes: `task check:changed_paths_are_classified`,
  `check:the_release_binary_checks_refuse_what_they_must`,
  `check:the_firecracker_fetch_checks_its_pins`.
- On the CI run of this change's pull request, these install steps pass with the new flags:
  - every install step of `ci.yml`'s `Gate`, `PostgreSQL`, `macOS` and `Firecracker VM` jobs;
  - the `build` rows of `release.yml` on `ubuntu-24.04`, `ubuntu-24.04-arm`, `macos-15` and
    `macos-15-intel`;
  - `sbom`.

  The report quotes one passing step per runner image. No re-run is planned.
- Guards: `git diff` against the base shows these unchanged:
  - the job list of each workflow (`grep -E '^  [a-z-]+:$'`), so no new job;
  - every `runs-on:`, `if:` and `needs:` line;
  - `check:vm` (`Taskfile.yml:333-342`);
  - `scripts/firecracker-fetch.sh` outside `:98`;
  - `scripts/changed-paths.sh`;
  - `scripts/gate-scripts.adversary-test.sh`.

  No ruleset or required check is touched.
- `task check` passes locally.

## Scope

Each line is **cited** (read at 5e8eac381) or **inferred**.

- **The flag set (D1):**
  - `.github/workflows/ci.yml:52`, `:67`, `:82`, `:96`, `:111`, `:182`, `:197`, `:295`, `:310`,
    `:362`, `:377`. Cited.
  - `.github/workflows/release.yml:258`, `:293`, `:295`, `:443`, `:929`, `:1027`, `:1110`, the three
    cosign steps alike. Cited.
  - `scripts/firecracker-fetch.sh:98` only. Its header (`:1-23`) says nothing of retries and stays
    as it is, as the guard in Acceptance requires. Cited.
- **The guard (D2):**
  - `scripts/check-downloads.sh`, new. Inferred.
  - `Taskfile.yml`: the task `check:every_download_retries_every_error` beside
    `check:the_firecracker_fetch_checks_its_pins` (`:328-331`), and its call in `check` (`:24`).
    Cited.
- **The case (D3):** `scripts/firecracker-fetch.test.sh`: the case before the summary (`:358-363`),
  and the header's list (`:5-13`). Cited. The task's `desc` (`Taskfile.yml:329`) names the retry.
  Cited.
- **Documents:**
  - `AGENTS.md` § Gate, the Firecracker paragraph (`:140-150`): one sentence that every download
    retries any error, held by `check:every_download_retries_every_error`. Cited.
  - `CHANGELOG.md` `## [Unreleased]`: an entry under a new `### Fixed` after `### Changed` (`:18`).
    Placement inferred.
- **Read only, cited:**
  - `scripts/changed-paths.sh:19-34`, `:126-127`;
  - `scripts/gate-scripts.adversary-test.sh:1-3`, `:314-324`;
  - `scripts/release-linux-binary.adversary-test.sh:1510-1512`, `:1535-1549`;
  - `scripts/release-linux-binary.sh:351-366`;
  - `scripts/check-postgres-options.sh:1-12`, `:178-183`, `:201`.
- **Collisions with `story:component-process-observe` (wave 57, U1):**
  - `AGENTS.md`: U1 edits the `crates/spindle-cli/` row (`:40`), and this story edits § Gate
    (`:140-150`). These are separate hunks. Cited from U1's Scope.
  - `CHANGELOG.md`: U1 adds under `### Added` (`:9`), this story under `### Fixed`. They are
    adjacent sections, resolved by whichever merges second. Cited.
  - No other shared file: U1's are under `crates/`, `docs/design/` and `website/docs/`, and this
    story touches none of them. Cited from U1's Scope.
- **Not in this story:**
  - downloads that are not `curl`: `cargo install` (`release.yml:264`, cargo's own retries),
    `pnpm install` (`:176`), the actions' own fetches;
  - a per-transfer `--max-time` or `--connect-timeout` against a transfer that hangs;
  - whether `check:vm` should stop after a failed fetch (`AGENTS.md:147-149`, by design);
  - a mirror or cache of the pinned archives.

## Delivered

Wave 57, unit U2, merged into wave/57 at 9e505713e (unit a7b4f2384, adversary cases f88a55327 merged at 72fcdfcb2, round 2 2220d6753). The 19 pinned `curl` downloads of `.github/workflows/ci.yml` (11), `.github/workflows/release.yml` (7) and `scripts/firecracker-fetch.sh:98` take `--retry 5 --retry-all-errors --retry-max-time 120` in place of `--retry 3`, which retried only 408, 429, 500, 502, 503 and 504; an answer such as the HTTP 618 that failed release.yml run 46655737344 and ci.yml run 46672816339 on 2026-12-01 is retried. `scripts/check-downloads.sh`, run by `task check:every_download_retries_every_error`, reads every workflow and non-test script as shell and fails naming `path:line` for a download without that flag set; the five loopback probes of `scripts/release-linux-binary.sh` pass it. Its test mode has 21 cases. `scripts/firecracker-fetch.test.sh` gains a case on a `file://` source missing at the first attempt, red on the base script after one attempt and green after.

The adversary found four red cases. The fetch test's retry case waited for curl 8.22's trace wording, which curl 8.10.1 and older write otherwise (8.5 runs the Gate); round 2 counts curl's failed-attempt lines on stderr and reads no wording. The check read only the first `curl` of a line, missed a `curl` behind an assignment, `env`, `sudo`, `timeout`, `xargs` or a path, and refused a comment or an echo that only names `curl`; round 2 reads each line as shell, split into commands. Three more of its cases catch four mutants of the check the unit's cases let through. `CHANGELOG.md` names the answers `--retry` retried.

Changed from the plan, during the wave:

- The fetch case watches curl's stderr, not a `--trace-ascii` file, which curl writes only at exit; it checks one or more failed attempts followed by exit 0.
- The check reads a command after `(`, `{`, a backtick, `&` and a workflow's `run:` too, and refuses a second `--retry` or `--retry-max-time` value on one line.
- No crate test was added; the workspace test count does not move with this unit.
- Pull request 157's Gate failed once on the runner's /bin/sh (dash): the fetch test wrote a shim with `echo`, whose `\047` dash reads as a quote. Round 3 (f56c2f879, merged at 22c759cc5) writes it with `printf` and adds `task check:no_script_passes_echo_a_backslash` (`scripts/check-echo.sh`, 8 cases), which fails on any `echo` that still gets a backslash, so the local gate on a host whose `sh` is bash catches it.
- The proof that the flags work on every runner is pull request 157's run, which ran the release builds on Linux and macOS because `release.yml` changed.
