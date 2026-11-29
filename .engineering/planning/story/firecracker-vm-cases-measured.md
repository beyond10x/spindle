---
format: aep.planning-md/3
id: story:firecracker-vm-cases-measured
kind: story
status: implemented
title: A CI job runs the Firecracker VM cases and measures them
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: .github/workflows/ci.yml
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: cited
  path: Taskfile.yml
- confidence: cited
  path: crates/spindle-docs/src/status.rs
- confidence: inferred
  path: crates/spindle-firecracker/tests
- confidence: cited
  path: crates/spindle-firecracker/tests/spindle-firecracker/adversary.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/adversary_w41_u1.rs
- confidence: cited
  path: crates/spindle-qemu/tests/spindle-qemu/guest_binaries.rs
- confidence: inferred
  path: scripts
- confidence: cited
  path: scripts/firecracker-fetch.test.sh
- confidence: cited
  path: scripts/gate-scripts.adversary-test.sh
- confidence: cited
  path: website/data/status.json
- confidence: cited
  path: website/docs/examples/rally.md
- confidence: cited
  path: website/docs/status.md
revision: 14
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T08:20:30Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-11-29T08:20:30Z", actor: "human:operator", revision: 11, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-11-29T10:23:26Z", actor: "human:operator", revision: 14, decided_on: {"recorded":{"test_result":2,"review_outcome":7}}}
---
# A CI job runs the Firecracker VM cases and measures them

## Outcome

A CI job named `Firecracker VM`, on `ubuntu-24.04`, runs `task check:vm` alone, and reports every
VM case's time. It is not a required check. `check:vm` runs a new task, `vm:firecracker`, before its
test step: the task fetches a pinned Firecracker binary and a pinned guest kernel into
`target/firecracker/` and checks their sha256 against one pin file in the repository. `check:vm`
then sets `SPINDLE_FIRECRACKER` and `SPINDLE_FIRECRACKER_KERNEL` to those files on its test command,
over any value of the caller, as it sets `SPINDLE_GUEST_BIN_DIR`. So the local `check:vm` and the
job run the same Firecracker and the same kernel, from the same pins, and the test step makes no
network call. The 45 s waits wave 41 set for the Firecracker cases are measured in that job.

## Why

Found by wave 41's U1 adversary. CI runs only `off_linux::` of both VM crates, on macOS
(`.github/workflows/ci.yml:271-272`), and the Linux gate skips ignored tests, so no CI job runs a
Firecracker VM case. Wave 41 cut the Firecracker waits from 90 s and 180 s to 45 s
(`crates/spindle-firecracker/tests/spindle-firecracker/firecracker.rs`, `adversary.rs`,
`rally.rs:166`, where the mixed rally plays both matches under one 45 s deadline) without a host
that could run them. The launcher's own waits (namespace 10 s, API socket 10 s, each API request up
to 10 s) come before a case's 45 s wait. The tree fetches neither the Firecracker binary nor a
guest kernel anywhere.

Decided when planned (wave 42):

- D1: the job runs all of `task check:vm`, the QEMU cases included (the mixed rally needs QEMU
  anyway): `qemu-system-x86`, a readable `/boot/vmlinuz-*`, `vhost_vsock`.
- D2: the guest kernel is the `vmlinux` from Firecracker's CI artefacts, with a sha256 pinned in
  the repository. Firecracker releases ship no kernel.
- D3: the Firecracker binary is the newest Firecracker release at implementation time, from its
  release tgz, with its sha256 pinned.
- The two URLs and their sha256 values live in one pin file that `vm:firecracker` reads (for
  example `scripts/firecracker-pins`, read by the task's script). They are not in the workflow's
  `env`, so there is one source for each pin, and the local gate equals the forge.
- `check:vm` gains `vm:firecracker` as a step before its `--no-run` build, and its test command sets
  `SPINDLE_FIRECRACKER='{{.ROOT_DIR}}/target/firecracker/firecracker'` and
  `SPINDLE_FIRECRACKER_KERNEL='{{.ROOT_DIR}}/target/firecracker/vmlinux'` beside
  `SPINDLE_GUEST_BIN_DIR`. The job's own steps set up the runner (KVM access, user namespaces,
  QEMU, musl) and then run `task check:vm`; it sets neither variable.
- The job is not a required check (main requires `common / Security and privacy`, `Gate`, `macOS`
  and `Build documentation`), so this changes no ruleset. A red `Firecracker VM` job blocks no
  merge.
- The runner needs `/dev/kvm` open to the runner user (a udev rule) and unprivileged user
  namespaces (`sysctl kernel.apparmor_restrict_unprivileged_userns=0`). If the runner cannot run
  Firecracker (no nested KVM, or the namespace refused), the story records that as a measured
  finding with the job's output, and the job stays, running what it can.

## Acceptance

Shown on this host (QEMU, no Firecracker installed):

- `task vm:firecracker` downloads the pinned Firecracker release and `vmlinux` into
  `target/firecracker/`, checks both with `sha256sum --check` against the pin file, and exits 0.
  With one digest in the pin file changed, it exits non-zero naming the file (shown once, then
  reverted). A second run with both files present downloads nothing.
- `git grep -n -E 'sha256|SPINDLE_FIRECRACKER' .github/workflows` finds no Firecracker or kernel
  digest and no `SPINDLE_FIRECRACKER` variable: the pins are only in the pin file.
- `task check:vm` with `SPINDLE_FIRECRACKER` and `SPINDLE_FIRECRACKER_KERNEL` set by the caller to
  a path that does not exist still runs the Firecracker cases against `target/firecracker/`: the
  task's values win (shown once).
- `task check:vm` runs the Firecracker cases on this host. Each case's time is in the report. The
  step after the build ends within 120 s and no test runs over 60 s. Each Firecracker case that
  fails here is named in the report with its cause.
- `scripts/check-postgres-options.sh` and `task check` exit 0 with the new job in `ci.yml`.

Shown by the PR's own run of the new job:

- The `Firecracker VM` job's last step is `task check:vm`. It prints the ten slowest tests, and its
  log holds every Firecracker case's result and time.
- Every Firecracker case passes in that run. Each case that fails there is filed as a backlog draft
  that names the case, its cause from the job's log and its time, and the story's report lists those
  drafts. If the runner cannot run Firecracker at all, the report quotes the job's line that says
  why, and that is filed as one draft.
- The job is not listed among main's required checks.

Documents: the status rows in `crates/spindle-docs/src/status.rs:222` (QEMU), `:229` (Firecracker) and `:376` (Rally, three
microVMs), regenerated into `website/data/status.json` and `website/docs/status.md` (`task docs-check` exit 0), `website/docs/examples/rally.md:129` and `AGENTS.md:125-131` no longer say the VM tests
are not in CI, and name the job and `task check:vm`.

## Scope

Derived 2026-11-29 by `story-scoper` at 104f6ce49. Every line is **cited** (read from the story or
the tree) or **inferred** (a reading that could be wrong).

- **Primary surface:** `.github/workflows/ci.yml`, a new job beside `check` (`:19`), `postgres`
  (`:137`) and `macos` (`:231`) — cited
- **Files:** `.github/workflows/ci.yml:271-272` (the `off_linux::`-only lines) — cited, read only
- **Files:** `Taskfile.yml` — a new task `vm:firecracker` beside `vm:guest-binaries` (`:241-244`);
  `check:vm` (`:246-252`) gains the `vm:firecracker` step and the two variables on its test
  command — cited
- **Files:** a pin file and the fetch script it is read by (for example `scripts/firecracker-pins`
  and `scripts/firecracker-fetch.sh`), new — inferred
- **Files:** `.config/nextest.toml:2-4` (8 threads, kill at 60 s) — cited, read only
- **Symbols:** `SPINDLE_FIRECRACKER` (`crates/spindle-firecracker/src/lib.rs:45`,
  `Firecracker::locate` `:169`), `SPINDLE_FIRECRACKER_KERNEL`
  (`tests/spindle-firecracker/firecracker.rs:102`, `adversary.rs:203`, `rally.rs:44`) — cited
- **Also likely:** `crates/spindle-firecracker/tests/spindle-firecracker/*.rs`, only if a case fails
  and the fix is in the same change — inferred
- **Documents:** `AGENTS.md:125-131`, `crates/spindle-docs/src/status.rs:222`, `:229`, `:376`, regenerated `website/data/status.json` and `website/docs/status.md`,
  `website/docs/examples/rally.md:129`, `CHANGELOG.md` — cited
- **Would collide with:** any unit editing `ci.yml`, `check:vm`/`vm:guest-binaries`, or the VM
  section of `AGENTS.md`
- **Safety fact:** the new job must not contain `check:postgres`, `SPINDLE_TEST_DATABASE_` or
  `postgres:<tag>`/`postgres@`, which `scripts/check-postgres-options.sh:126-131` scans for in every
  workflow line outside the postgres job — step 2, unproven
- **Unknown until one run:** nested KVM for Firecracker on the runner, `Kernel::discover` on the
  runner's kernel, `musl-tools` for `ring` and `libsqlite3-sys` in the musl build

## Delivered

Wave 42, unit U2, merged into wave/42 at c5a59bfe6 (unit 4bc2e0c29, adversary merge 80feb53d2 of 99428866b, round 2 4208b1f71). The adversary's red case: a failed Firecracker fetch stopped `check:vm` before its test step, so no QEMU case ran.

Changed from the plan, during the wave:

- `vm:firecracker` runs with `ignore_error`. `firecracker-fetch.sh --check` after the test step fails `check:vm` when the pinned files are missing or wrong, and writes nothing.
- The pins are Firecracker v1.18.0 and the kernel `vmlinux-6.18.62` from Firecracker's CI files; the older `v1.x/` CI folders stop at v1.15.
- The rally ceiling case's guest memory is 384 MiB: the guest initramfs grew to 44.8 MiB, past the old 192 MiB.
- The deep-state-path drop case keeps the namespace open while it looks for leftover processes; it failed in 1 of 6 full runs before.
- Outside the planned scope: the spindle-qemu cases that run `task check:vm` stub the fetch, so the normal test step makes no network call and does not rewrite `target/firecracker` under running VM cases.
- On this host all 24 Firecracker cases pass; the CI job's first run is on the wave's pull request.
