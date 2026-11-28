---
format: aep.planning-md/3
id: review-result:wave36-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 36 U2
relations:
- reviews: story:toolchain-install
revision: 1
---
```
unit: story:toolchain-install; head dbd8fe73d plus de0f4ca5c (branch adv/w36-u2)
verdict: BROKEN
cases: executed 20→23, red 3
origin: introduced 3 / pre-existing 0 / undecided 0
wrote-outside-worktree: 8 paths, all in the assigned scratch directory (part 6)
needs-coordinator: none
```

## 1. Diff stat (dbd8fe73d..de0f4ca5c)

```
 .../tests/spindle-cli/adversary_w36_u2.rs          | 397 +++++++++++++++++++++
 crates/spindle-cli/tests/spindle-cli/main.rs       |   1 +
 2 files changed, 398 insertions(+)
```

Test files only. No implementation file touched.

## 2. Cases added (crates/spindle-cli/tests/spindle-cli/adversary_w36_u2.rs)

The cases were written first and run alone:
`SLOT_TIMEOUT=30m cargo nextest run -p spindle-cli --locked --test spindle-cli -E 'test(/adversary_w36_u2::/)'`.
In that run the file also held five probes, all green (part 5). The probes were then removed, so
the committed file holds only the three red cases.

### a_malformed_version_argument_exits_1_as_the_same_pin_does_not_2 (:325), RED

A pin file holding `version = "v0.30.0"` makes `install` exit 1. Then `toolchain install v0.30.0`
should exit 1 with nothing cached.

```
assertion `left == right` failed: nothing was cached, yet the exit status is the one documented for a release cached without a signature: status: Some(2)
stderr:
error: invalid value 'v0.30.0' for '[VERSION]': `v0.30.0` is not an exact release `X.Y.Z`
  left: Some(2)
 right: Some(1)
```

### an_https_install_follows_a_protocol_relative_redirect_to_the_host_it_names (:350), RED

The base is a TLS stub on 127.0.0.1, its CA given through SSL_CERT_FILE. For the archive it answers
`302 Location: //127.0.0.1:<mirror>/blobs/<archive>`.

```
assertion `left == right` failed: origin saw ["GET /releases/0.30.0/SHA256SUMS HTTP/1.1", "GET /releases/0.30.0/b10x-spindle-0.30.0-x86_64-unknown-linux-gnu.tar.gz HTTP/1.1", "GET //127.0.0.1:33173/blobs/b10x-spindle-0.30.0-x86_64-unknown-linux-gnu.tar.gz HTTP/1.1"], mirror saw []: status: Some(1)
stderr:
b10x-spindle: b10x-spindle 0.30.0 lists b10x-spindle-0.30.0-x86_64-unknown-linux-gnu.tar.gz in SHA256SUMS but publishes no such asset
  left: Some(1)
 right: Some(0)
```

### a_percent_encoded_file_url_reads_the_directory_it_names (:384), RED

The release directory is `release mirror`, and the base is `file://<root>/release%20mirror`.

```
assertion `left == right` failed: file:///…/target/tmp/.tmpmR998i/release%20mirror: status: Some(1)
stderr:
b10x-spindle: b10x-spindle 0.30.0 is not released at file:///…/release%20mirror: it has no SHA256SUMS
  left: Some(1)
 right: Some(0)
```

## 3. Suite run, after the cases existed

Before, with my file deselected:
`SLOT_TIMEOUT=30m cargo nextest run -p spindle-cli --locked --no-fail-fast -E 'test(/toolchain/) and not test(/adversary_w36_u2::/)'`
gave `Summary [0.096s] 20 tests run: 20 passed, 887 skipped`, exit 0.

After:
`… -E 'test(/toolchain/) or test(/adversary_w36_u2::/)'` gave
`Summary [0.124s] 23 tests run: 20 passed, 3 failed, 884 skipped`, exit 100. The three failures
are the cases above.

`cargo clippy -p spindle-cli --locked --tests -- -D warnings` exits 0, and rustfmt --check is clean.

## 4. Findings (cover de0f4ca5c = dbd8fe73d plus tests)

| # | file:line | verdict | origin | severity |
|---|---|---|---|---|
| F1 | crates/spindle-cli/src/cli.rs:920 | CONFIRMED | introduced | warning |
| F2 | crates/spindle-cli/src/toolchain.rs:585 | INFEASIBLE | introduced | note |
| F3 | crates/spindle-cli/src/toolchain.rs:495 | INFEASIBLE | introduced | note |

**F1: exit status 2 has two meanings.**

- What was measured: the version is parsed by a clap `value_parser` (cli.rs:920, and :936 for
  `which`). For a malformed version clap exits 2. The cli reference the unit regenerated
  (website/docs/reference/cli.md:14, from crates/spindle-docs/src/cli.rs:111) documents 2 as "a
  release cached without a signature". The acceptance says an unknown version exits 1, and the same
  text in the pin file does exit 1.
- What reaches it: any `toolchain install <typo or v-prefixed tag>` in a CI step. A step that
  accepts 2 as "cached, unsigned" carries on with nothing cached.
- Fix: take VERSION as a String and parse it in `toolchain::run` with anyhow, so it exits 1.

**F2: a protocol-relative redirect goes to the wrong host.**

- What was measured: a `Location` starting with `/` is joined onto the current authority, so
  `//host/path` becomes `https://<origin>//host/path`. The 404 that follows is then reported as
  "publishes no such asset". A relative `Location` without a leading `/` is refused as "not
  https://".
- What reaches it: nothing found. GitHub answers with an absolute https Location.
- Fix: resolve the Location as an RFC 3986 reference against the current URL, then apply the https
  check.

**F3: a percent-encoded file:// base is not decoded.**

- What was measured: the path after `file://` is used verbatim. `%20` is not decoded, and
  `file://localhost/p` is read as the relative path `localhost/p`.
- What reaches it: nothing found in the repository. A file URL that a URL library builds for a path
  with a space would hit it.
- Fix: percent-decode the path, and accept an empty or `localhost` host.

## 5. Attacked, not broken

- **Tar traversal and symlinks.** I built an archive with a `../escape` member and a symlink at the
  expected member pointing to /bin/sh. It exits 1, nothing is written outside, nothing is cached
  (probe green). `extract` reads one regular file into memory and writes no member.
- **A different member.** Only the exact path `<package>/b10x-spindle` of a regular-file entry is
  taken.
- **SHA256SUMS matching.** Names are matched exactly, the `*` marker is stripped, and CRLF is
  handled by `str::lines`. A refused SHA256SUMS bundle exits 1 naming it (probe green).
- **Cosign skipped by version parsing.** `Release` rejects `-rc` and anything that is not X.Y.Z,
  and compares numerically, so 1.0.0 and 0.100.0 are both at or above 0.29.0.
- **Identity regex.** It is anchored, its dots are escaped, the repository and workflow are fixed,
  and it allows only the release's tag or main.
- **`/` or `..` in a version.** The parser refuses both.
- **Partial installs.** The staging directory `.X.partial-<pid>` is removed on drop, and `list` and
  `which` skip names that do not parse as a version.
- **Concurrent installs.** Six installs of the same version all exit 0 and leave one entry (probe
  green).
- **Pin format and extra keys.** Both are refused, through `deny_unknown_fields` and the format
  check.
- **Relative `SPINDLE_TOOLCHAIN_DIR`.** It is ignored (the unit's own test covers this).
- **Redirect downgrade.** An https to http redirect is refused before connecting (probe green), and
  an absolute https redirect is followed (probe green).

## 6. Paths written outside the worktree

All under <local path>

- u2/run1.log
- u2/before.log
- u2/after.log
- u2/clippy.log
- u2/adversary_w36_u2.with-probes.rs
- u2/trim.rs
- u2/commit-msg.txt
- U2-r1.md

## 7. Findings block

```findings
- file: crates/spindle-cli/src/cli.rs
  line: 920
  category: acceptance
  severity: warning
  verdict: CONFIRMED
  origin: introduced
  message: a malformed VERSION argument exits 2 through clap, the status the cli reference documents for a release cached without a signature, while the same pin exits 1
- file: crates/spindle-cli/src/toolchain.rs
  line: 585
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a protocol-relative Location is joined onto the current host instead of naming a new one, and the 404 that follows is reported as an unpublished asset
- file: crates/spindle-cli/src/toolchain.rs
  line: 495
  category: boundary
  severity: note
  verdict: INFEASIBLE
  origin: introduced
  message: a file:// base is used without percent-decoding, so a %20 directory or file://localhost is not found
```
