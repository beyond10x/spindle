---
format: aep.planning-md/3
id: story:toolchain-install
kind: story
status: draft
title: b10x-spindle installs a pinned release of itself
relations:
- serves: vision:spindle
revision: 2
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

- `toolchain install <version>` against a recorded release page (a local stub, no network in the
  test step): the archive for the host target is fetched, a wrong `SHA256SUMS` entry is refused with
  exit 1 naming the asset, a matching one is cached; a second install of the same version fetches
  nothing.
- `toolchain list` prints the cached versions, oldest first; `toolchain which` names the version and
  its reason.
- An unknown version or a target with no archive exits 1 naming what is missing.
- `website/docs/reference/cli.md` is regenerated; each test ends within 60 s; no PostgreSQL-lane
  test.

## Notes

A backlog draft from a consumer's request. It enters no wave until accepted. Open: whether `which`
reads a pin from a project file (as `ess` reads `requires:`), and whether the cosign check is
required or used when `cosign` is on the path.

## Decided by the requester

Answered by the requesting consumer on 2026-11-28:

- D1 the pin: `which` and `install` read a pinned version from a project file when one exists; an
  explicit `<version>` on the command line wins over it.
- D2 the checks: the `SHA256SUMS` check is always required. The cosign check is required for every
  release that publishes a signature (0.29.0 and later); a release whose asset has no signature
  bundle is reported by name and does not pass silently.

Acceptance lines for D1 and D2:

- With a project file pinning a version, `toolchain which` names that version and the file; with
  `<version>` given as well, it names the given version.
- Against a recorded release that publishes `<asset>.sigstore.json`, a bundle that does not verify
  is refused with exit 1 naming the asset; against a recorded release with no bundle, the command
  names the missing signature in its output and its exit code says so.
