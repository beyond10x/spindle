---
format: aep.planning-md/3
id: review-result:wave57-u2-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
approve

**What I read:** 1 item to judge (`story:ci-downloads-retry-every-error`) and 1 item running beside it (`story:component-process-observe`, U1).
- **Surfaces:** I placed U2's surface from its own citations and found 0 surfaces by inference only. Every curl line it cites matches the code at 5e8eac381 (`git grep curl`), and so do `Taskfile.yml:24` and `:328-342` and `AGENTS.md:133-150`. I could place every item; none was left unplaced.
- **U1's surface:** read from its Scope section and from `git diff --stat 5e8eac381 unit/w57-observe`. U1 touches no file under `.github/`, `scripts/` or `Taskfile.yml`.
- **Shared files are in separate places:**
  - `AGENTS.md`: U1 changes lines 32, 38 and 40. U2 changes §Gate at lines 140-150.
  - `CHANGELOG.md`: U1 adds 14 lines after line 16, inside `### Added` and before `### Changed` at line 18. U2 adds a new `### Fixed` after the end of `### Changed`, which ends at line 30. Even counting git's 3 lines of context, the two changes do not overlap. U2's Scope names both shared files.
- **Acceptance reads:** I traced 1 to something U1 produces, and no `depends_on` edge records it. That is `kpi/baseline/test.json`: U1 raises `test.workspace.tests` from 2860 to 2877. U2's acceptance only says U2's own change does not move that figure, so it holds whichever unit lands first. It is not a reader waiting on its producer.
- **Other reads:** `task check`, the CI run on the pull request, and the `git diff` guards on workflow jobs, `check:vm`, `firecracker-fetch.sh`, `changed-paths.sh` and `gate-scripts.adversary-test.sh`. U1 writes none of them.
- **Work directories:** the existing `check-postgres-options.sh test` copies only the files it reads into `target/check-postgres-options` (`scripts/check-postgres-options.sh:181-182`, `:203`). A new script of the same shape stays inside its own worktree.

**What I could not establish:**
- The real Unreleased section at merge time may differ from 5e8eac381 if another branch adds to `CHANGELOG.md` before U2 lands. Only U1 was in view.
- One point outside my lane (acceptance or design): the body does not say how big the "copy of the tree" in `check-downloads.sh test` is. If it copied more than the workflow and script files it reads, that would affect the 60 s per-test bound, not concurrency.

```findings
[]
```
