---
format: aep.planning-md/3
id: review-result:wave36-adversary-U2-r2
kind: review-result
status: active
title: Adversary, round 2, on wave 36 U2
relations:
- reviews: story:toolchain-install
revision: 1
---
```
unit: story:toolchain-install round 2; head d2903f853 plus 424ba260d (branch adv/w36-u2)
verdict: BROKEN
cases: executed 24→31, red 4
origin: introduced 4 / pre-existing 0 / undecided 0
wrote-outside-worktree: 11 new paths, all in the assigned scratch directory (part 6)
needs-coordinator: none
```

## 1. Diff stat (d2903f853..424ba260d)

```
 .../tests/spindle-cli/adversary_w36_u2.rs          | 81 ++++++++++++++++++++++
 1 file changed, 81 insertions(+)
```

Test file only.

The three round-1 cases are green on d2903f853.

## 2. Cases added (crates/spindle-cli/tests/spindle-cli/adversary_w36_u2.rs)

The cases were run alone first:
`SLOT_TIMEOUT=30m cargo nextest run -p spindle-cli --locked --no-fail-fast --test spindle-cli -E 'test(/adversary_w36_u2::/)'`.
In that run the file also held four probes, all green (part 5). The probes were then removed.

### a_network_path_redirect_has_its_dot_segments_removed (:427), RED

The origin answers `Location: //127.0.0.1:<mirror>/x/../blobs/<archive>`.

```
assertion `left == right` failed: mirror saw ["GET /x/../blobs/b10x-spindle-0.30.0-x86_64-unknown-linux-gnu.tar.gz HTTP/1.1"]: status: Some(1)
stderr:
b10x-spindle: b10x-spindle 0.30.0 lists b10x-spindle-0.30.0-x86_64-unknown-linux-gnu.tar.gz in SHA256SUMS but publishes no such asset
```

### an_absolute_redirect_has_its_dot_segments_removed (:441), RED

The origin answers `Location: https://127.0.0.1:<mirror>/x/./../blobs/<archive>`.

```
assertion `left == right` failed: mirror saw ["GET /x/./../blobs/b10x-spindle-0.30.0-x86_64-unknown-linux-gnu.tar.gz HTTP/1.1"]: status: Some(1)
```

### an_uppercase_file_scheme_reads_the_directory_it_names (:457), RED

The base is `FILE://<abs releases dir>`.

```
b10x-spindle: SPINDLE_TOOLCHAIN_BASE_URL=FILE:///…/releases is refused: a release is fetched over https:// or read from a file:// URL or a directory, never over plain http
  left: Some(1)
 right: Some(0)
```

### a_file_url_without_an_authority_reads_the_directory_it_names (:470), RED

The base is `file:/<abs releases dir>`.

```
b10x-spindle: b10x-spindle 0.30.0 is not released at file:/…/releases: it has no SHA256SUMS
  left: Some(1)
 right: Some(0)
```

## 3. Suite run, after the cases existed

Before, with my file deselected:
`… -E 'test(/toolchain/) and not test(/adversary_w36_u2::/)'` gave `24 tests run: 24 passed`,
exit 0.

After:
`… -E 'test(/toolchain/) or test(/adversary_w36_u2::/)'` gave
`31 tests run: 27 passed, 4 failed`, exit 100. The four failures are the cases above.

`cargo clippy -p spindle-cli --locked --tests -- -D warnings` exits 0, and rustfmt --check is clean.

## 4. Findings (cover 424ba260d = d2903f853 plus tests)

| # | file:line | verdict | origin | severity |
|---|---|---|---|---|
| R2-F1 | crates/spindle-cli/src/toolchain.rs:608 | INFEASIBLE | introduced | note |
| R2-F2 | crates/spindle-cli/src/toolchain.rs:604 | INFEASIBLE | introduced | note |
| R2-F3 | crates/spindle-cli/src/toolchain.rs:515 | INFEASIBLE | introduced | note |
| R2-F4 | crates/spindle-cli/src/toolchain.rs:522 | INFEASIBLE | introduced | note |

**R2-F1 and R2-F2: dot segments are kept when the Location has an authority or a scheme.**

- What was measured: `resolve` returns a network-path reference (:608) or an absolute reference
  (:604) without `remove_dot_segments`. RFC 3986 5.2.2 applies it in both branches. The unit's own
  doc comment says the reference is resolved per 5.2.
- What reaches it: nothing found. GitHub's asset redirect carries no dot segments, and the server
  usually normalizes such a path itself.
- Fix: run `remove_dot_segments` on the path part in both branches.

**R2-F3: an uppercase `FILE://` scheme is refused as plain http.**

- What was measured: `strip_prefix("file://")` is case-sensitive, while the https check ignores
  case. So `FILE://` falls into the refusal, and its message names plain http.
- What reaches it: nothing found.
- Fix: compare the scheme case-insensitively.

**R2-F4: `file:/path` is read as a relative directory.**

- What was measured: `file:/path` (RFC 8089, no authority) does not contain `://`. It falls to the
  plain-path branch and is read as the relative directory `file:/path`. The only signal is "not
  released at …".
- What reaches it: nothing found.
- Fix: read `file:` without an authority as a local path, or refuse every `file:` that is not
  `file://`, naming the expected form.

## 5. Attacked, not broken

Each probe ran against d2903f853 and was green.

- **Other commands' exit codes.** The `try_parse` change does not leak:
  - `check` with no argument exits 2, an unknown command exits 2, and `--no-such-flag toolchain`
    exits 2.
  - `--help`, `--version`, `toolchain --help` and `help toolchain` exit 0.
- **Redirect chain bound.** Ten redirects are followed and an eleventh is refused with exit 1.
- **Redirect scheme and userinfo.** A Location of `ftp://`, `//user@host` or `file:///` is refused
  with exit 1. The mirror gets no request and nothing is cached.
- **Percent-decoding.** `%00` and `%2e%2e` in a file URL exit 1 and cache nothing. The base names
  only the directory; release and asset names are fixed and validated, so a decoded `..`, `/` or
  invalid UTF-8 cannot leave that directory.
- **By reading the code:**
  - Dot segments above the root stop at `/`.
  - An empty Location loops until the redirect bound.
  - `file://LOCALHOST` is accepted (covered by the unit's own test).
  - `named()` is sound, because `Cli` has no global flag and no inferred subcommands.

## 6. Paths written outside the worktree (new this round)

All under <local path>

- u2/r2-append.rs
- u2/r2-run1.log
- u2/adversary_w36_u2.r2-with-probes.rs
- u2/r2-trim.rs
- u2/r2-before.log
- u2/r2-after.log
- u2/r2-clippy.log
- u2/commit-msg-r2.txt
- U2-r2.md

The round-1 paths are still there.

## 7. Findings block

```findings
- file: crates/spindle-cli/src/toolchain.rs
  line: 608
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a network-path Location is requested with its dot segments kept, against RFC 3986 5.2.2
- file: crates/spindle-cli/src/toolchain.rs
  line: 604
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: an absolute Location is requested with its dot segments kept, against RFC 3986 5.2.2
- file: crates/spindle-cli/src/toolchain.rs
  line: 515
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: an uppercase FILE:// base is refused with a message about plain http while HTTPS:// is taken
- file: crates/spindle-cli/src/toolchain.rs
  line: 522
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a file:/path base without an authority is read as the relative directory "file:/path" instead of read or refused
```
