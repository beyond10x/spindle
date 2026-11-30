---
format: aep.planning-md/3
id: review-result:wave53-u2-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
- reviews: story:kpi-ci-job-figures
revision: 1
---
needs-revision

story:kpi-sampled-band-holds-runner-spread — D6 says U2 replaces U1's D12, keeps `ci.gate.wall_ms` on U1's 20-run `main` seed and seeds `ci.docs.wall_ms` itself. But U1 (status active, revision 12) still carries D12 and is seeding now on draft PR 149: that work re-seeds the Gate and docs entries of `kpi/baseline/ci.json` and `ess/kpi/ci.json:12`, `:32` from at least 5 pull-request attempts. Neither body says U1's seed round stops, so "the unit that merges second rebases these lines" would have to choose between two different seeds. A 5-run Gate spread would also make U2's `reband` refuse, and its expected 22 % would fail (surface cited, both bodies). The fix is either an ordering edge with the shared entries as its reason, or a revision of U1's D12 that drops the Gate and docs re-seed — <local path> :244-248; <local path> :206

story:kpi-sampled-band-holds-runner-spread — D6 claims to list every U1 file that U2 edits, and the list leaves out two:
- `CHANGELOG.md`: U2 must change U1's entry. It still reads "provisionally until they are re-seeded … the Gate from 20 and Build documentation from 7", which U2's outcome makes false.
- `AGENTS.md`: U1 changed it at `:227-235`; U2 edits `:43`.

Both are cited; U1 added both changes in merge 2a63c06fc. The fix is either an ordering edge or splitting the paragraph's ownership — plan :199-202, :309; <local path>

story:kpi-sampled-band-holds-runner-spread — Its `CHANGELOG.md` line (inferred, no position given) collides with release/0.46.0 (PR 148, open), and the body never mentions the release. The release inserts `## [0.46.0] - 2026-11-30` directly under `[Unreleased]`, so once `main` is merged into `wave/53`, U1's and U2's entries land under 0.46.0 as plain text. Wave 52 needed fixup ae6700500 for the same thing. The fix is either an ordering edge after `main` with 0.46.0 is merged into `wave/53`, or leaving the line to the coordinator's changelog fixup — plan :309; `git diff 31bb3954b origin/release/0.46.0 -- CHANGELOG.md` (+`## [0.46.0]` at :9)

story:kpi-sampled-band-holds-runner-spread — The fresh `ci.docs.wall_ms` seed counts only PR 149 Build documentation runs with an exact cache match. Release/0.46.0 rewrites `Cargo.lock` (40 lines) and `Cargo.toml`, which the rust-cache key hashes. So PR 149 runs made after `main` gains 0.46.0 miss the cache until `main` saves a new one, and the body orders the seed against neither event. This rests on an inferred surface: how the cache key is formed was not read. The fix is either an ordering edge to the release's merge or naming the run window in D4 — plan :175-180; <local path> :80-84

story:kpi-sampled-band-holds-runner-spread — Its acceptance reads state that U1 produces, and the draft carries no relations and asks for no `depends_on: story:kpi-ci-job-figures` edge. That state is U1's spreads in `kpi/baseline/ci.json`, U1's wall-step `check` output on PR 149, rows 62-64 of the catalogue table, and `scripts/kpi-ci-span.sh` for the seed. D6 only orders the two by where U2 branches — plan :196-198, :244-251; `aep plan artifact show story:kpi-sampled-band-holds-runner-spread` (not in the store)

What I read: one drafted item (surface: 1 cited, 0 inferred, 0 not placeable; the `CHANGELOG.md` line and the test-module placement inside it are inferred), compared against U1 and release/0.46.0. I traced 5 acceptance reads to a producer (4 to U1, 1 to the release); 0 are recorded by a `depends_on` edge. Commands and files:
- the brief, the procedure and the rubric;
- the draft body;
- `git log --graph` and `git diff --stat` for U1's merge (2a63c06fc^1..2a63c06fc) and for `31bb3954b..origin/release/0.46.0`, plus the diffs of `CHANGELOG.md` and `AGENTS.md`;
- U1's story (D12, acceptance), `.engineering/waves/wave-53.md`, `kpi/baseline/ci.json`, `ess/kpi/ci.json`, `pages.yml`;
- `gh pr list`, `aep plan artifact show/relations`.

What I could not establish:
- Whether U1's seed round on PR 149 has already written anything beyond b9b1dc193.
- How rust-cache forms its key.
- Out of my lane:
  - `.engineering/waves/wave-53.md:22-23` still says "One unit; nothing runs beside it" (scope/design).
  - `CHANGELOG.md:37-38` has no blank line before `## [0.45.0]` (pre-existing, U1).
  - Whether `approval-record:wave53-approval` covers U2 (D5) is design or acceptance.

```findings
- file: <local path>
  line: 208
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "D6 replaces U1's D12 and keeps ci.gate.wall_ms on U1's 20-run main seed while U1 (active, revision 12, D12 still in its body) is re-seeding the Gate and docs entries of kpi/baseline/ci.json and ess/kpi/ci.json:12/:32 from >=5 PR 149 attempts right now; neither body says U1's seed round stops, so the two write different seeds into the same entries and a 5-run Gate spread would make U2's reband refuse and its 22 % acceptance fail (cited, both bodies; see also kpi-ci-job-figures.md:157-172, :206)"
- file: <local path>
  line: 199
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D6's list of the U1 files U2 edits leaves out CHANGELOG.md and AGENTS.md, both changed by U1 in 2a63c06fc and both edited by U2 (Scope :309); U2 must also change U1's CHANGELOG.md:34-37 text, which says the Gate and docs seeds are provisional until re-seeded from PR re-runs (cited)"
- file: <local path>
  line: 309
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "U2's CHANGELOG.md line (inferred surface, no position given) collides with release/0.46.0 (PR 148), which inserts '## [0.46.0] - 2026-11-30' directly under [Unreleased], so merging main into wave/53 moves U1's and U2's entries under 0.46.0 as plain text (as fixup ae6700500 handled for wave 52); the body does not mention the release"
- file: <local path>
  line: 175
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "Inferred surface: the fresh ci.docs.wall_ms seed counts only PR 149 Build documentation runs with an exact cache match, release/0.46.0 rewrites Cargo.lock and Cargo.toml (which the rust-cache key hashes, not read), so PR 149 runs made after main gains 0.46.0 miss until main saves a new cache, and the body orders the seed against neither event"
- file: <local path>
  line: 244
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "The acceptance reads state U1 produces (its kpi/baseline/ci.json spreads, its wall-step check output on PR 149, catalogue rows 62-64, scripts/kpi-ci-span.sh), but the draft carries no relations and asks for no depends_on: story:kpi-ci-job-figures edge; D6 orders the two only by the branch point"
```
