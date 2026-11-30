---
format: aep.planning-md/3
id: review-result:wave50-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 50
relations:
- reviews: story:run-reads-cloudspec-events-environment
- reviews: story:an-update-that-writes-the-identity-moves-the-row
revision: 1
---
needs-revision

Finding lines (one per story whose body has to name the shared surface):

story:run-reads-cloudspec-events-environment — U1 and `story:an-update-that-writes-the-identity-moves-the-row` both regenerate `website/docs/status.md` and `website/data/status.json` (cited: `crates/spindle-docs/src/main.rs:9` says these are generated from `status.rs`, and `docs-check` fails on a stale page, `Taskfile.yml:311-314`), yet the "Shared with U2" line lists only `CHANGELOG.md` and `status.rs` — <local path>

story:an-update-that-writes-the-identity-moves-the-row — the same pair collides on those two generated pages (cited, same evidence), and its acceptance "`task docs-check` passes" cannot hold on its own branch unless U2 commits the regenerated pages, which U1 also commits; the scope's shared-files line omits them, and only the wave page (`wave-50.md:30-32`) says the coordinator regenerates after each merge. Name the generated pages in the Shared line, with an ordering edge that records them (or have the acceptance run `docs-check` only after the merge) — <local path> s3-acceptance.md:33

What I checked and found clear:
- **`CHANGELOG.md`:** both bodies admit it, in different subsections.
- **`status.rs`:** both admit it. The rows are about 240 lines apart (`:503-508` and `:257-263`).
- **Test modules:** the cli `tests/spindle-cli/main.rs` and the kernel `main.rs` are separate files. Each story adds its own `mod` line.
- **`Taskfile.yml`:** only U1 edits it. U2's postgres case reads the lane at `:211`, but U2 does not change the file and U1's `env -u` edit leaves the `-E` filter alone.
- **Crates:** U1's `spindle-capability/src/environment.rs` helper and U2's `spindle-kernel/src/execute.rs` change do not overlap. `s3-scope.md:20-21` lists `spindle-cli` as not touched.

What I read: 2 stories (10 plan files), `wave-50.md`, `approval.md`, `critics/par-r1.md` and the brief. I also read the code at 49631a56b with `git show` and `git ls-tree`: `Taskfile.yml`, `crates/spindle-docs/src/{main,status}.rs`, `website/docs/status.md`, `website/data/status.json`, `CHANGELOG.md`, `website/docs/concepts/{deployment-targets,specification}.md` and the cli `tests/main.rs`. I did not run `aep plan artifact show`, `graph` or `waves`.

Surfaces: 2 items placed **cited**, 0 placed only by inference, 0 unplaced. Sub-surfaces the scopes mark inferred are the new test files, `CHANGELOG.md` and the docs rows. Acceptance reads traced to a producer in the set: 0. Of those, 0 are recorded by a `depends_on` edge, because there are none to record.

What I could not establish:
- Whether the store holds a `depends_on` or `scope` edge between the two drafts, since I did not run the graph.
- Whether the adversary's carried files at 1a38cf2f7 touch anything beyond those listed (I did not read that branch).
- Out of my lane: U1 changes `run --help` in `cli.rs`, which regenerates `website/docs/reference/cli.md` (`spindle-docs/src/main.rs:6-8`). U1's scope does not name that page. U2 does not touch it, so it is not a collision, and it belongs to the scope critic.

```findings
- file: <local path>
  line: 32
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "U1 and story:an-update-that-writes-the-identity-moves-the-row both regenerate website/docs/status.md and website/data/status.json from status.rs (cited, crates/spindle-docs/src/main.rs:9; docs-check fails on a stale page), but the Shared-with-U2 line lists only CHANGELOG.md and status.rs"
- file: <local path>
  line: 22
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "this story and story:run-reads-cloudspec-events-environment both regenerate website/docs/status.md and website/data/status.json (cited), the Shared line omits them, and the acceptance at s3-acceptance.md:33 (task docs-check passes) requires them regenerated on this branch; name the pages and record an ordering edge, or move the docs-check acceptance to after the merge"
```
