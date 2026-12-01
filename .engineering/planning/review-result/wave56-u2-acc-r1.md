---
format: aep.planning-md/3
id: review-result:wave56-u2-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 56 U2
relations:
- reviews: story:postgres-lane-lease-case-headroom
revision: 1
---
approve

Nothing in the acceptance would change what was drafted, so there are no findings. The checks below are the ones that could have gone wrong, and each held.

- **Observable:** every bullet is a test name, a figure from the JUnit report or CI log, a `git diff` guard or a task exit. The 7.5 s ceiling is in the acceptance. The "well under" in the Outcome is pinned by that ceiling and by the 15 s per-test bound.
- **Transition:** each new case says what it does before the change.
  - The default case fails to compile before, because the field does not exist. The story where I saw this convention, `story:test-step-headroom`, does the same.
  - The refusal case fails before because `run` tries to connect.
  - The paused-leader case fails before because the line comes after 6.334 s.
  - The foreign-table-lock case fails before because `t2` lands `201`.
  - The CI bullet contrasts the earlier 10.7 to 18.0 s with at most 7.5 s now.
  - The docs row has no row before, so a row afterwards is a visible change.
- **One statement:** the bullet list has the same shape as the accepted `story:test-step-headroom` acceptance, and each bullet is a single check.
- **Tree check:** I read the code the acceptance names.
  - `Database` has public fields, so the default case can read the bound without an accessor.
  - `postgres_store_wait` is re-exported at `crates/spindle-kernel/src/lib.rs:87`.
  - The lease refusal test the new one sits beside is at `crates/spindle-cli/tests/spindle-cli/postgres.rs:383-400`.
  - `Taskfile.yml:283` has `each-test-within.sh 15`.
  - The postgres nextest profile writes `junit.xml` (`.config/nextest.toml:38-39`).
  - `PAUSED_TAKEOVER` is at `replicas.rs:914`, and the foreign-table-lock case's 11 s lock and `took < 11 s` assertion are at `adversary_w31_u6.rs:1949-1953,1964`.

Read: 1 body, `.engineering/planning/story/postgres-lane-lease-case-headroom.md`. The story is not in the store yet, so there was no id to run `aep plan artifact show` on.

I could not establish whether CI will read at most 7.5 s on the day. That is a measurement the plan says it will quote, not something I can check by reading.

Out of my lane:
- **Scope:** the claim that the foreign-table-lock case and the paused-leader case are the only two sharing the cause.
- **Parallel safety:** the `CHANGELOG.md` adjacency with U1.
- **Design:** the choice of 1 to 10 for the setting's range.

```findings
[]
```
