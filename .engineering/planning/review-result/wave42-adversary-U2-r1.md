---
format: aep.planning-md/3
id: review-result:wave42-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 42 U2
relations:
- reviews: story:firecracker-vm-cases-measured
revision: 1
---
Adversary, round 1, on wave 42 U2 (story:firecracker-vm-cases-measured), unit 4bc2e0c29.
Cases committed at 99428866b on adv/w42-u2: 11 cases, 1 red on the unit.

Verdict: NEEDS-CHANGE.

1. Taskfile.yml:261, introduced, NEEDS-CHANGE. `check:vm` stopped at a failed `vm:firecracker`, so
   a failed fetch (no network, a moved URL, a wrong pin) ran no test step and lost every QEMU
   result, the loss wave 41's story:vm-tests-under-the-runner-budget was written against. Red
   case `scripts/gate-scripts.adversary-test.sh:279-307` with a `cargo` stub and an `sh` stub whose
   fetch exits 1: "check:vm with its Firecracker fetch failing (exit 201) ran no test step, so no
   QEMU case ran". Fixed in round 2 (4208b1f71): `vm:firecracker` runs with `ignore_error: true`,
   and `firecracker-fetch.sh --check` after the test step fails `check:vm`.
2. scripts/firecracker-fetch.test.sh, introduced, CONFIRMED. Nine mutants of
   `firecracker-fetch.sh` survived the unit's 9 cases; the ten new cases kill eight of them. The
   ninth (dropping `length($3) != 64`) is equivalent: `sha256sum --check` refuses the line. Two of
   the survivors matter on a routine pin move: a moved release or kernel pin left the old binary
   or kernel link in place.

Attacked without a break: a partial download or digest mismatch (no file takes the final name,
part files removed); two fetches at once (whole-file renames); a fetch over a tree that holds the
files (nothing rewritten); the caller's `SPINDLE_FIRECRACKER*` (overridden on the test command);
the normal test step (no network call, the fetch is stubbed); the CI job's setup; a kernel URL
ending in `/vmlinux` (the fetch fails safe with the kernel in place).

Round 2 also replaced the awk interval `{64}` in the fetch test with a form mawk accepts without
interval support. gate-scripts adversary 47, firecracker-fetch 23 cases passed; check:vm 75 of 75.
