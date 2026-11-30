---
format: aep.planning-md/3
id: review-result:wave50-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
needs-revision

Both round-1 findings are resolved. One new finding on U1's last acceptance line. The wave page, both scopes, both acceptance files, S3's decisions and outcome, and the store's relations for both drafts were read. The code was not re-read; round 1 did that and none of the round-2 changes add a file to the code surface.

**Round-1 findings**
- **U1 scope omits the generated status pages (`ind-par-r1.md:5`): resolved.** `s1-scope.md:32-35` lists `cli.md`, `status.md` and `status.json`. `s1-scope.md:36-41` names `status.md` and `status.json` as shared with U2, gives the merge order and says the coordinator regenerates them after U2's merge. `wave-50.md:29-36` and `approval.md:3` say the same.
- **U2 scope omits them, and its `docs-check` acceptance cannot hold on its branch (`ind-par-r1.md:7`): resolved.** `s3-scope.md:22-24` and `:25-30` name the pages. `s3-acceptance.md:41-44` regenerates them on U2's branch and again on `wave/50` after the merge. The shared-file admission and the merge order are written in prose.

**Not a finding: the store holds no `depends_on` edge.** `aep plan artifact show` for both drafts lists only `serves` and `informed_by`. The "depends on U1 for merge order only" in `s3-scope.md:28-29` and `wave-50.md:32` is plan text alone. Nothing in the rubric requires a store edge, and the shared surface is admitted in both bodies. If the coordinator wants `aep plan artifact waves` to enforce the order, it adds the edge.

**New finding.** U1's acceptance at `s1-acceptance.md:79-80` says `task docs-check` passes "again on `wave/50` after both units are merged". That reads state U2's merge produces (its `status.rs` row and the regenerated pages), so U1 cannot be checked until U2 has landed. The plan orders U2 after U1, so the ordering runs the wrong way. The coordinator's regeneration after U2's merge is already in `wave-50.md:34-36` and `s1-scope.md:39-41`. It should leave U1's acceptance, which should end at the branch check.

**Checked, clear**
- **U2's kernel files:** the `re_key.rs` module, the postgres case and the `mod` lines in the kernel `main.rs` collide with nothing in U1. U1's new test module and `mod` line are in the cli's separate `main.rs` (`s1-scope.md:26-29`).
- **`Taskfile.yml`:** only U1 edits it. U2's postgres case only reads the lane (`s3-acceptance.md:28-30`).
- **Surfaces:** 2 items placed **cited**, 0 inferred, 0 unplaced. The scopes mark the new test files and `CHANGELOG.md` inferred.
- **Acceptance reads traced to a producer in the set:** 1 (the line above). `depends_on` edges recording it: 0, and the plan states the opposite direction.
- **Out of my lane, not counted:** `s3-acceptance.md:31-34` has a case that "passes before as well". That is the acceptance critic's to judge.

```findings
- file: <local path>
  line: 79
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "U1's docs acceptance says task docs-check passes again on wave/50 after both units are merged, which reads the pages U2's merge and the coordinator's regeneration produce (cited: s1-scope.md:39-41, wave-50.md:34-36), while the plan orders U2 after U1; end U1's acceptance at the branch check and leave the wave/50 check to the coordinator's step"
```
