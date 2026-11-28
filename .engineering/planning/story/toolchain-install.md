---
format: aep.planning-md/3
id: story:toolchain-install
kind: story
status: implemented
title: b10x-spindle installs a pinned release of itself
relations:
- serves: vision:spindle
scope:
- confidence: inferred
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Cargo.lock
- confidence: inferred
  path: README.md
- confidence: cited
  path: crates/spindle-cli/Cargo.toml
- confidence: inferred
  path: crates/spindle-cli/build.rs
- confidence: cited
  path: crates/spindle-cli/src/cli.rs
- confidence: cited
  path: crates/spindle-cli/src/main.rs
- confidence: inferred
  path: crates/spindle-cli/src/toolchain.rs
- confidence: cited
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/toolchain.rs
- confidence: inferred
  path: crates/spindle-docs/src/cli.rs
- confidence: inferred
  path: crates/spindle-docs/src/status.rs
- confidence: inferred
  path: website/data/status.json
- confidence: cited
  path: website/docs/reference/cli.md
- confidence: inferred
  path: website/docs/status.md
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "proposed", to: "active", at: "2026-11-28T21:52:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":7}}}
- {from: "active", to: "implemented", at: "2026-11-28T23:50:43Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
## Outcome

`b10x-spindle toolchain install <version>` downloads a released `b10x-spindle` for the host's
target from the release page, checks it against the release's `SHA256SUMS` (and its cosign bundle,
since 0.29.0 signs every asset), and caches it. `toolchain list` lists the cached releases and
`toolchain which` prints the release that would run here and why, in the shape of
`ess specify toolchain`. A consumer that runs `b10x-spindle conform --suite` in CI pins its version
with one command instead of a shell install script and a fetch step.

## Why

Requested on 2026-11-28 by a consumer that runs `b10x-spindle conform --suite` in CI: today it keeps
a shell install script and a fetch step only to get a pinned `b10x-spindle`. `ess` already offers
the same through `ess specify toolchain install|list|which`.

## Acceptance

Every line runs against a recorded release directory given as a `file://` base (D5), a private
cache directory and a POSIX sh stub `cosign` on a private `PATH`; no network in the test step.

- `toolchain install <version>` of a signed release (0.29.0 or later): the archive for the host
  target is fetched, its `SHA256SUMS` entry matches, the stub `cosign` is called on the archive and
  on `SHA256SUMS` with the release workflow's identity and issuer (D6) and exits 0, and the binary is
  cached at `<X.Y.Z>/b10x-spindle`; exit 0.
- A wrong `SHA256SUMS` entry is refused with exit 1 naming the asset; nothing is cached.
- A bundle the stub `cosign` does not verify is refused with exit 1 naming the asset; nothing is
  cached.
- A signed release with no `cosign` on `PATH` is refused with exit 1 naming `cosign`; nothing is
  cached (D7).
- A release before 0.29.0 with no bundle is cached, one line of the output names the asset whose
  signature bundle is missing, and the exit code is 2. A release of 0.29.0 or later with no bundle for its archive is
  refused with exit 1 naming the asset; nothing is cached (D8).
- A second install of a cached version exits 0 after the recorded release directory has been
  removed, so it fetched nothing.
- With a project file pinning a version, `toolchain install` with no `<version>` installs the pinned
  one; with a `<version>` it installs that one (D1).
- The pin file is `spindle-toolchain.toml` with `format = "spindle-toolchain/1"` and
  `version = "X.Y.Z"`; the nearest one at or above the working directory is used, so a file in a
  parent directory is found from a subdirectory, and a nearer file wins over a farther one (D3).
- The cache directory is `$SPINDLE_TOOLCHAIN_DIR` when it is absolute, else
  `$XDG_CACHE_HOME/b10x-spindle/toolchains`, else `$HOME/.cache/b10x-spindle/toolchains`: with each
  of the three set in turn (and the ones before it unset or relative), an install lands in that
  directory (D4).
- With a project file pinning a version, `toolchain which` names that version and the file; with a
  `<version>` given as well, it names the given version and `the argument` as its reason (D1, D9).
- With neither a pin file nor an argument, `toolchain which` names this `b10x-spindle`'s own
  version with the reason `this b10x-spindle`; in every case it says whether the named version is
  cached (D9).
- `toolchain list` prints the cached versions oldest first (0.9.0 before 0.29.0), and `list` and
  `which` mark a release cached without a signature as unsigned (D8).
- An unknown version, or a target with no archive, exits 1 naming what is missing.
- A plain `http://` base in `SPINDLE_TOOLCHAIN_BASE_URL` is refused with exit 1 naming the URL (D5).
- `website/docs/reference/cli.md` is regenerated and `task docs-check` passes; each test ends within
  60 s; no PostgreSQL-lane test.

## Notes

A backlog draft from a consumer's request. The host operator accepted it for wave 36 on 2026-11-28
(D-W36-toolchain A). The two open questions it carried are answered below by the requester (D1, D2)
and when scoped (D3-D9).

## Decided by the requester

Answered by the requesting consumer on 2026-11-28:

- D1 the pin: `which` and `install` read a pinned version from a project file when one exists; an
  explicit `<version>` on the command line wins over it.
- D2 the checks: the `SHA256SUMS` check is always required. The cosign check is required for every
  release that publishes a signature (0.29.0 and later); a release whose asset has no signature
  bundle is reported by name and does not pass silently.

The requester's acceptance lines for D1 and D2 are in `## Acceptance`, with the exit codes of D7
and D8.

## Scope

Read on 2026-11-28 at 9a6bb69c (release 0.30.0).

- `crates/spindle-cli/src/cli.rs` (cited): a `Command::Toolchain { command: ToolchainCommand }`
  after `Command::State`, and `ToolchainCommand { Install, List, Which }` beside `StateCommand`.
  The clap types live here because the library is only `cli` and `spindle-docs` reads it.
- `crates/spindle-cli/src/main.rs` (cited): `mod toolchain;` and one arm in `fn run`, the only
  exhaustive match of `Command`.
- `crates/spindle-cli/src/toolchain.rs` (inferred, new): fetch, check, verify, extract, cache,
  list, which.
- `crates/spindle-cli/tests/spindle-cli/toolchain.rs` (inferred, new) and one `mod toolchain;` line
  in `crates/spindle-cli/tests/spindle-cli/main.rs` (cited).
- `crates/spindle-cli/Cargo.toml`, `Cargo.lock` (cited): `flate2` (`rust_backend`) and `tar`, as
  `ess-cli` has them; no new HTTP or hash crate (the hyper and rustls client of `calls.rs` and
  `ess_conformance::known_failures::sha256` are already dependencies).
- `crates/spindle-cli/build.rs` (inferred): the host target triple from cargo's `TARGET`.
- `website/docs/reference/cli.md` (cited, generated by `task docs-generate`);
  `crates/spindle-docs/src/cli.rs` (inferred: the exit-status line and the command list of its
  test); `crates/spindle-docs/src/status.rs`, `website/docs/status.md`, `website/data/status.json`
  (inferred: a `shipped` item); `README.md`, `AGENTS.md`, `CHANGELOG.md` (inferred).
- Release format, read from `.github/workflows/release.yml`: tags are bare `X.Y.Z`; the archive is
  `b10x-spindle-<X.Y.Z>-<target>.tar.gz` holding `b10x-spindle-<X.Y.Z>-<target>/b10x-spindle`;
  `SHA256SUMS` is in `sha256sum` format; each asset and `SHA256SUMS` have `<asset>.sigstore.json`
  from 0.29.0; the signer is
  `https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/<X.Y.Z>` (or
  `@refs/heads/main` for a backfilled asset), the issuer `https://token.actions.githubusercontent.com`.

## Decided when scoped

- D3 the pin file: `spindle-toolchain.toml` with `format = "spindle-toolchain/1"` and
  `version = "X.Y.Z"`, the nearest one at or above the working directory. No existing file takes
  the pin: `ess-inputs.yaml` `requires:` is ESS's field, and the conformance-counts and environment
  documents refuse unknown fields.
- D4 the cache: `$SPINDLE_TOOLCHAIN_DIR` when absolute, else `$XDG_CACHE_HOME/b10x-spindle/toolchains`,
  else `$HOME/.cache/b10x-spindle/toolchains`; each release in `<X.Y.Z>/b10x-spindle`, extracted to a
  temporary directory in the cache and renamed into place.
- D5 the source: `SPINDLE_TOOLCHAIN_BASE_URL` takes `https://`, `file://` or a plain path; plain
  `http://` is refused. The default is the release page above. Redirects are followed over HTTPS
  only. Tests use a `file://` directory: no network in the test step.
- D6 the signature check runs the external `cosign` binary:
  `cosign verify-blob --bundle <asset>.sigstore.json --certificate-identity-regexp <the signer above>
  --certificate-oidc-issuer https://token.actions.githubusercontent.com <asset>`, on the archive and
  on `SHA256SUMS`. Tests put a POSIX sh stub `cosign` on a private `PATH`.
- D7 a signed release with no `cosign` on `PATH`: refused, exit 1, naming `cosign`; nothing cached.
  A bundle that does not verify: refused, exit 1, naming the asset; nothing cached.
- D8 a release before 0.29.0 has no bundle: it is cached, one line names the missing signature, and
  the command exits 2; a marker beside the cached binary keeps `list` and `which` reporting it as
  unsigned. A release of 0.29.0 or later with no bundle for its archive is refused with exit 1
  naming the asset.
- D9 `which` prints the version, then `reason:` (`the argument`, `pinned in <file>`, or
  `this b10x-spindle`), then the binary path and whether it is cached.

## Delivered

Wave 36, unit U2, merged into wave/36 at 2f05122e (unit dbd8fe73, rounds 2 and 3 d2903f85 and e26f975a); adversary round 1 found a malformed version exiting 2 and two URL forms, round 2 four URL forms; all fixed.

Changed from the plan, by the coordinator during the wave:

- Every command line `toolchain` refuses exits 1, never 2, so 2 means only a release cached without a signature; other commands keep clap's 2.
- A redirect Location is resolved per RFC 3986 (dot segments removed) before https is required; a `file:` base is percent-decoded, case-insensitive, and its host is empty or `localhost`; `file:/abs` reads that path.
- `install` with neither a version nor a pin exits 1 asking for one; a cached unsigned release exits 2 again; a release before 0.29.0 that has a bundle is verified.
- Checked once outside the test step against the release page with cosign 3.1.6: `install 0.30.0` exit 0, `install 0.28.0` exit 2 and marked unsigned.
