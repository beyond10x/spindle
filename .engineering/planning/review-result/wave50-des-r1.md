---
format: aep.planning-md/3
id: review-result:wave50-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
approve

What I read: the 10 plan files, wave-50.md, approval.md and the earlier self-review critic files des-r1 and des-r2 (read for orientation, not relied on). I read the two store drafts with `aep plan artifact show`, plus `relations`, `graph` and `validate`, and the code at 49631a56b: `execute.rs`, `execute/affects.rs`, `execute/delete.rs`, `store.rs`, `sqlite.rs`, `serve.rs`, `egress.rs`, `main.rs`, `cloudspec.rs` and `environment.rs`.

I walked 14 `depends_on`, `informed_by` and `serves` edges around the two stories, outside the set as well. I found no edge between the two stories and no cycle. The only `depends_on` leaving either story is `story:run-reads-cloudspec-environment` to `story:probes-answer-without-a-caller`, both implemented. The store validator printed only the old `review_outcome` reminders, which are not my findings.

Acceptance reads traced to a producer inside the set: 0.
- s1 reads the existing `ingress` fixture and the egress tests' stub.
- s3 reads the fixture and cases carried from `adv/w49-u3`, which is outside the set.
- Neither reads anything the other writes.

Shape:
- **Split abstraction:** none. U1 is the CLI plus one helper in `spindle-capability`, and U2 is the kernel's supplied-instance branch. Each is demonstrable on its own.
- **Seams that hold:**
  - s1's call-per-consumer design matches the code. `environment.rs:107-110` keeps one call per event, and `egress.rs:154-156` keys lanes by (component, call).
  - s3's group of a removal plus a creation commits through the store's existing `commit_all` and `grouped` paths, the same as `deletes:` beside `affects:`.
- **Horizontal slice:** none.

What I could not establish:
- Out of my lane (parallel safety): the wave page says U1 merges before U2 because of `CHANGELOG.md` and `status.rs`, but no `depends_on` edge records that order. U1 also edits `Taskfile.yml:211`, the postgres lane that s3's acceptance runs through (`s3-acceptance.md:26-28`).
- Out of my lane (acceptance): `s3-decisions.md:30-32` says a conflicting creation "is retried as any conflicting write is". The code I read shows no retry in the kernel. `StoreError::Conflict` surfaces as `HostError::Store`, which the conformance runner maps to unavailable at `crates/spindle-conformance/src/establish.rs:52`. The sentence should say the group is refused and the caller sees the store error.
- Out of my lane (store text): the drafts in the store (revision 1) still hold the older text. Examples are s1's "named both by the variable and by `[egress]` exits 2" line and s3's "or refused as unsupported" alternative. They disagree with the plan files' D5 in both stories. The plan files have to replace them before the approval record.
- Unease, not a finding: s1 ties the 0.44.0 promise (single form and state directory) to the several-consumers form, which is not on cloudspec's main yet. If cloudspec changes that form, the single-form delivery is held up. The design is one mechanism with one call name each, so the shape itself is sound.

```findings
[]
```
