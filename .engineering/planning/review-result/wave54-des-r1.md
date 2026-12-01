---
format: aep.planning-md/3
id: review-result:wave54-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:committed-events-survive-restart
revision: 1
---
needs-revision

All three stories are the right shape individually. Neither draft has a split abstraction, a horizontal slice, a cycle or a serialising chain. Two findings remain, both against `story:test-step-headroom`.

- `story:test-step-headroom` — its 90 s acceptance and its KPI seed read the CI test-step time of "one commit of this change" (`:201`) or "the merged commit" (`:160`), without saying which commit. In wave 54 that commit can include the sibling stories that add tests to the same step (multi-process cases from `story:committed-events-survive-restart`, 19 from `story:front-ingress`). `story:committed-events-survive-restart` says the figure "moves with both" (`committed-events-survive-restart.md:322`). D5 A (`:168-172`) fixes only a merge order and records no edge. The body should name the measured commit as this unit's own commit on main, or as the integration commit after the siblings. It should also say where the 120 s consumption of the siblings is checked. — `<local path>`, `:160`, `:168-172`
- `story:test-step-headroom` — D3 A builds the conformance fixture "once per test run" in a disk cache under `target/`, but nextest runs the 33 tests as parallel processes on 8 threads. It names no lock or atomic publish for the first concurrent readers, so each could build its own copy and the saving would not appear. A nextest setup step would solve this, but `:209` forbids any change to `.config/nextest.toml`. The acceptance case (`:192-196`) reads sequentially, so it cannot show this. D3 should name the build-once mechanism for concurrent processes, and the case should read concurrently. — `test-step-headroom.md:149-153`, `:192-196`, `:209`

I did not make `story:committed-events-survive-restart` or `story:kpi-take-refuses-an-empty-measurement` a finding. Their acceptance lines read only existing state: `Store::events_after` from the implemented `story:events-read-from-store`, the implemented `story:command-with-unpublished-event-served`, `Taskfile.yml` and temporary repositories. Their declared edges and relations match their bodies.

**What I read:** 4 artifacts (3 drafts plus `front-ingress` as a neighbour), through the body files, `aep plan artifact show` for the stored versions of the three and their implemented dependencies, `relations`, `graph` (3079 edges, so I walked outside the set) and `validate` (it printed only the existing review-result notes, then `valid`). I found no cycle and no chain. No `depends_on` edge runs between the three. I traced 14 acceptance reads to a producer in the set (the report cases, the `check:kpi` directory, the `test.workspace.step_ms` figure). One has no edge: `test.workspace.step_ms`, which headroom reads and `committed-events-survive-restart` changes (finding 1). The others read producers outside the set (the implemented stories, Taskfile, workflows).

**What I could not establish:**
- I did not read the Gate logs behind the replay figures in `test-step-headroom.md`. I did not open the analysis scripts in `tsh/`; the numbers are the drafter's.
- Out of my lane, parallel safety: `REFUSED_WITH_COMPONENT` is stated as an absolute count from 27, going to 26 in `committed-events-survive-restart.md:183` and to 25 in `front-ingress.md:242`, so the two collide on one constant. Both stories edit the `RunComponent` conflicts in `cli.rs` and the `spindle-cli` row at `AGENTS.md:40`.
- Out of my lane, parallel safety: headroom's refactor of `SETTLE_WITHIN` (`component.rs:909`) and the new replay wait in `committed-events-survive-restart.md:234-236` share one function and one bound. Headroom's `listener.rs` and `surface.rs` hunks overlap `story:front-ingress`.
- Out of my lane, acceptance: the 20-attempt "one commit" figure needs a CI run per unit, which the worktree flow may not give.

```findings
- file: <local path>
  line: 201
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the 90 s acceptance and the KPI seed read the CI test-step time of 'one commit of this change' (:201) or 'the merged commit' (:160), which in wave 54 can include the sibling stories' new multi-process cases (committed-events-survive-restart.md:322 says the figure moves with both), and D5 A (:168-172) records only a merge order, no edge; the body should name the measured commit (this unit's own commit on main, or the integration commit after the siblings)"
- file: <local path>
  line: 149
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D3 A builds the conformance fixture once per run in a disk cache, but names no lock or atomic publish for the first concurrent readers across nextest's 8 parallel test processes, and :209 forbids any .config/nextest.toml change, which excludes a setup step; the fixture case (:192-196) reads sequentially, so it cannot show a single build under concurrency"
```
