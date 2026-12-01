---
format: aep.planning-md/3
id: review-result:wave57-u2-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
approve

**What I read:** the story body (279 lines), the wave 57 neighbour `story:component-process-observe` (U1), and the targets of the proposed relations: `epic:kpi-ratchet`, `story:kpi-sampled-band-holds-runner-spread`, `story:firecracker-vm-cases-measured` and `vision:spindle`. Commands: `aep plan artifact relations`, `show` for each of those, and `validate` (it printed `valid`, plus stale review-outcome warnings that have nothing to do with this story). In the tree at 5e8eac381 I checked all 24 `curl` lines with `git grep`, plus `scripts/firecracker-fetch.sh:90-105`, `scripts/firecracker-fetch.test.sh:1-40` and the wiring in `Taskfile.yml:12-31` and `:320-342`.

**Edges:** I walked 11. Four are this story's proposed edges: one `serves`, one `decomposes`, two `informed_by`. Seven are U1's: one `serves`, one `decomposes`, five `depends_on`, and I followed them outside the set. No edge points into the new story, so it can't be part of a cycle. Its own outgoing edges only mean "shaped by" or "breaks a larger artifact into smaller work", so nothing waits on another item.

**Acceptance reads:** I traced 9 reads to their producer. Eight are written by the story itself: the 19 call sites, `scripts/check-downloads.sh`, its fault-injected copies, the new `firecracker-fetch.test.sh` case, the three existing tasks, the CI run of its pull request, the `git diff` guards, and `task check`. The ninth is `kpi/baseline/test.json` `test.workspace.tests`. U1 changes that file in the same wave, but the line only claims that this story adds no crate test, which can be checked on its own unit branch. So 0 reads needed a `depends_on` edge and 0 lack one.

**Shape:** the flag change, the guard and the behaviour case together make one outcome that can be shown on its own. It isn't half of something split across two items, it isn't a slice by layer, and it doesn't hide a dependency on U1.

**What I could not establish:**
- Out of my lane, for the acceptance critic. Step D2 A says the check reads every `scripts/*.sh` that is not a test (`*.test.sh`, `*adversary*`). `scripts/check-downloads.sh` is itself such a file. Its `test` mode writes fault lines like `x=$(curl --fail -o f URL)` (body lines 131-133 and 206-207), which its own `check` would flag. That would break "On the change's tree it passes" (body line 194) unless the script excludes itself or writes its fault lines in a form its own rule doesn't match.
- Out of my lane, for the scope critic. `decomposes epic:kpi-ratchet` (D5 A) ties the story to an epic whose Outcome it moves no figure of; the body says so itself (body lines 176-179). The choice is put to the operator as D5, so it is not a finding here.
- Out of my lane, for the parallel-safety critic. U1 and U2 both edit `AGENTS.md` and `CHANGELOG.md`. The body states this and the hunks are separate (body lines 267-273).
- Not verified: whether curl writes a failed `file://` open into `--trace-ascii`, which the D3 wrapper depends on. The body marks this as inferred (body lines 155-156).

```findings
[]
```
