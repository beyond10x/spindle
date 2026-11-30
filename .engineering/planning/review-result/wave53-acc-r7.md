---
format: aep.planning-md/3
id: review-result:wave53-acc-r7
kind: review-result
status: active
title: Plan critic (acceptance), round 7, on wave 53
relations:
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

story:kpi-ci-job-figures — the acceptance has no check for the D10 rewrite of the docs entry's `measured_by` ("in the last step" to the last step before Upload), so the story closes the same whether `ess/kpi/ci.json:31` is rewritten or still says "in the last step", and no existing check reads that field (`kpi-catalogue.adversary-test.sh` `catalogue_lines` leaves it out) — <local path>

**What I read:** one artifact, `story:kpi-ci-job-figures` revision 6 in full. I diffed it against revision 5, read the scoper's report, and checked the cited lines at a981cd904:
- `ci.yml:15-30, 120-136, 232-297` and `pages.yml:1-82`
- `Taskfile.yml:40-48, 60-64, 130-138, 554-595`
- `scripts/kpi-catalogue.adversary-test.sh:55-110`
- `crates/spindle-kpi/src/baseline.rs:150-270` and `rules.rs:205-240`
- `ess/kpi/ci.json` and `kpi/baseline/docs.json`

I did not run `aep plan artifact show`. The body came from the file the brief named.

**What the checks confirmed:**
- The baseline's `spread` stores the run count and the first and last run ids, so the "at least 20 / 5 runs" bullet can be checked from the file.
- `check:changed_paths_are_classified` runs `gate-scripts.adversary-test.sh` (`Taskfile.yml:60-64`).
- The note D7 relies on ("no … on HEAD^1", `rules.rs:227-232`) contains no "not held". So the bullet "no not held line for lane ci" can pass on the pull request that adds `kpi/baseline/ci.json`.
- I read rust-cache at the pinned commit `6323deb1`, fetched through `gh api` into the critics scratch directory and deleted afterwards. `cache-hit` is true only on an exact key match (`src/restore.ts:45-62`). The key is the job id, the OS and architecture, the rustc version, env vars prefixed CARGO/CC/CFLAGS/CXX/CMAKE/RUST, and the lockfiles and manifests (`src/config.ts:80-160`). It does not include the workflow file. So this story's own pull request should get `true` when `Cargo.lock` and the manifests are unchanged, and the "no not held" bullet looks reachable. The implementor still owes the report line D11 asks for.

**What I could not establish:**
- Whether the Gate's wall step calls `cargo`. The bullet that uses a stub `cargo` assumes all three wall steps do, but only D14 (macOS) says so. `pages.yml:73` and `Taskfile.yml` use `cargo run` everywhere, so this is likely, not stated.
- Out of my lane (design or scope): D12 seeds the Gate from `main` runs that do not have wave 52's extra work in `task check`. The plan gives no path for the case where the pull request's Gate then fails as worse, and the acceptance requires "compared and passing".

```findings
- file: <local path>
  line: 109
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance has no check for the D10 rewrite of the docs entry's `measured_by` (\"in the last step\" to the last step before Upload), so the story closes the same whether `ess/kpi/ci.json:31` is rewritten or still says \"in the last step\", and no existing check reads that field (`kpi-catalogue.adversary-test.sh` `catalogue_lines` leaves it out)"
```
