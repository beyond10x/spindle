---
format: aep.planning-md/3
id: review-result:wave53-u2-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
revision: 1
---
approve

All five findings from round 1 are fixed in revision 2, and the revision broke nothing I could find in the acceptance:

1. **Fresh seeds now have a rule to fail against.** A new line at :291-296 says every committed percent, the two fresh seeds included, equals ceil(150 × max(max − median, median − min) / median) of its spread. It also runs `task kpi:reband` on all nine figures and expects an empty `git status --short`. `ci.docs.wall_ms` gets its own line naming run 46411284374. That run id passes the `runs` parser, because `<run>/<attempt>` is a single word (`baseline.rs:176-202`), and `kpi-ci-span.sh:86` prints it in that form.
2. **The `check` case now shows the change.** It runs on the committed files. At 18336e24e it fails with band 20601, and `band(76299, 27)` gives 20601. With the change's files it passes, and the 106819 and 106820 edges still hold at band 30520.
3. **The D1 report line now matches Why § 1.** It uses groups G1 to G5, with 44 + 20 + 22 + 6 + 7 = 99 jobs placed.
4. **The 1 s claim is no longer a timed test.** The case asserts no time, and the time is read from nextest's `PASS [ x s]` line.
5. **The Gate attempts of pull request 149 now have an acceptance line.** It checks them against the edges 106819 and 555100. `band(455000, 22)` gives 100100, so the 555100 edge is right.

New lines, also checked:
- The D5 line now names `approval-record:wave53-approval`.
- The `reband` cases now cover both the widen-with-decision path and the narrower path.
- `grep -n "provisionally" CHANGELOG.md` finds only `CHANGELOG.md:35` at 18336e24e, so expecting it to print nothing marks a real change.
- U1's revision 8 diff hands the re-seed of `ci.gate.wall_ms` and `ci.docs.wall_ms` to this story, and nothing in it contradicts this story's acceptance.

What I read: the band story (`diff r1 → r2` of `kpi-sampled-band-holds-runner-spread.md`), U1's revision 8 diff (`diff kpi-ci-job-figures.r7.md kpi-ci-job-figures.md`), and in the tree at 18336e24e: `baseline.rs:176-202`, `scripts/kpi-ci-span.sh` and `grep -n provisional CHANGELOG.md`.

What I could not establish: none.

```findings
[]
```
