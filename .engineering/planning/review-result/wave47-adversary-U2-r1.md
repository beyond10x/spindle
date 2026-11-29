---
format: aep.planning-md/3
id: review-result:wave47-adversary-U2-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 47 U2
relations:
- reviews: story:docs-page-check-cached
revision: 1
---
U2 adversary round 1: findings cover 881f8aab5; cases 2a9d02cad on adv/w47-docs. Verdict NEEDS-CHANGE; executed 60 -> 63, red 3.

Red cases (scripts/gate-scripts.adversary-test.sh, pages.yml section):
- :486 the rust-cache step before the toolchain step is not refused (D1).
- :498 continue-on-error on Check generated pages is not refused; the bound and the drift check stop failing the job.
- :502 rust-cache with cache-targets: false (or save-if: false) is not refused; no input of the cache step is checked.

Notes:
- pages.yml:43 CONFIRMED: a silent cache loss returns the step to about 499 s, under the 660 s bound (D3 by choice; the warm figure is story:kpi-docs-figures').
- within.sh CONFIRMED: the Outcome says a hang ends the step; within.sh never stops its command, only the job's 15-minute timeout does.
- pages.yml:39 INFEASIBLE: one more Rust cache per main push and PR ref beside 14.9 GB of active caches; eviction not measured.

Attacked, not broken: warm run compiles spindle-cli and its workspace dependencies (rust-cache drops workspace crates) in about 11.5 s, as the Gate's docs-check shows (run 46285178249); cache key collision none; Cargo.lock bump falls back to the prefix; 660 s is 32 % over the slowest cold step; planning condition holds; awk portable under gawk --posix and --traditional; each of the 12 stubs fails with its own tag.
