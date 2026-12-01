---
format: aep.planning-md/3
id: review-result:wave57-u2-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
needs-revision

.engineering/planning/story/ci-downloads-retry-every-error.md — Scope lists an edit to the `firecracker-fetch.sh` header (`:1-23`, "which says the download retries"), but the Acceptance guard requires that file to stay "unchanged outside `:98`". The header at 5e8eac381 says nothing about retries, so the edit is also more than the Outcome asks for. Either remove the header edit from Scope, or allow it in the guard and say in the Outcome that the header changes. — .engineering/planning/story/ci-downloads-retry-every-error.md:246 (Scope), :230 (guard); scripts/firecracker-fetch.sh:1-23 at 5e8eac381

**What I read:** 1 artifact (the body at `w57/plan/ci-downloads-retry-every-error.md`) and the brief. At 5e8eac381 I also read:
- `git grep` for curl, wget and retry across `.github`, `scripts`, `Taskfile.yml`, `AGENTS.md`, `website`, `docs` and `README.md`;
- `Taskfile.yml:18-30` and `:325-345`, `AGENTS.md:130-152`, `CHANGELOG.md:1-22`;
- `scripts/firecracker-fetch.sh:1-25` and `:85-110`, `scripts/firecracker-fetch.test.sh:1-15` and `:350-366`, `scripts/release-linux-binary.adversary-test.sh:1500-1560`;
- `epic/kpi-ratchet.md:40-50`, and `aep plan artifact graph` filtered for download, retry, curl and fetch.

**Promises found and traced: 9 of 9.**
1. The zig download in `release.yml` retries a 618.
2. The `firecracker-fetch.sh` download retries a 618.
3. Every `curl --retry 3` download changes. The tree has exactly 19 (11 in `ci.yml`, 7 in `release.yml`, 1 in `firecracker-fetch.sh`), matching Why § 2. The other curl calls are the 5 loopback probes in `release-linux-binary.sh`, which the body excludes.
4. The fix is in the measure, not a rerun habit. The guard and the test case carry this.
5. No ruleset, required check or gates-policy change.
6. No committed Python.
7. Every case has no network request and ends under 60 s.
8. Public wording. I found no names or local paths in the body.
9. It joins wave 57 next to U1, sharing only `AGENTS.md` and `CHANGELOG.md`.

No other artifact in the graph already covers this work. Downloads other than curl (`cargo install`, `pnpm`, the actions' own fetches) are left out under "Not in this story", so they are not a gap.

**What I could not establish:**
- The runners' curl versions. The body marks them as inferred; whether the flags work there is for the acceptance or design critic.
- `decomposes epic:kpi-ratchet` (D5) only loosely matches that epic's Outcome. The body says so itself and offers B (no epic), so it is an open decision, not reach beyond the parent.
- Out of my lane: whether a failed `file://` open shows up in the trace as an `Info` line (D3, inferred in the body) is for the acceptance critic.

```findings
[{"file": ".engineering/planning/story/ci-downloads-retry-every-error.md", "line": 246, "category": "scope", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "Scope lists an edit to the firecracker-fetch.sh header (:1-23, \"which says the download retries\"), but the Acceptance guard (:230) requires that file to stay unchanged outside :98, and the header at 5e8eac381 says nothing about retries; either remove the header edit from Scope or allow it in the guard and the Outcome"}]
```
