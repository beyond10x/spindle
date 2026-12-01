---
format: aep.planning-md/3
id: review-result:wave54-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:committed-events-survive-restart
revision: 1
---
needs-revision

The revision closes my round 1 findings 1 and 3 and partly closes finding 2. It also introduces two new collisions. `story:kpi-take-refuses-an-empty-measurement` is unchanged and still has no findings.

What changed against round 1:
- **`cli.rs` and `REFUSED_WITH_COMPONENT` in headroom (finding 1 in part):** headroom now adds no `run` flag. An acceptance line forbids a change to `cli.rs` or `REFUSED_WITH_COMPONENT` (test-step-headroom.md:261-263), and D2 B names the old surface as avoided. That part is closed.
- **`Linking` in headroom (finding 1 in part):** it now needs a `settle_within` field in `Linking` (`crates/spindle-cli/src/component.rs:34-43`). It reads that value from a setting via `component.rs:522-528`. This is the new collision below.
- **Committed-events' entry for headroom (finding 2):** it now names the shared hunks in `host/component.rs` and the merge order, so that part is closed. Parts of the entry are stale, see the findings.
- **Measured commit (finding 3):** headroom's acceptance and D4 now measure and seed on the wave 54 integration commit (test-step-headroom.md:198-209, :252-254). Committed-events says the same (committed-events-survive-restart.md:244-246). That is closed, and no `depends_on` edge is needed because the body states the measurement runs after the merge.

Findings:

- story:test-step-headroom — `Linking` (`crates/spindle-cli/src/component.rs:34-43`), the two literals of it in `main.rs` and `run_component.rs` are shared surfaces the Scope does not name. All are cited, and `story:committed-events-survive-restart` edits each of them.
  - Headroom adds `settle_within` beside `link_within` (test-step-headroom.md:278-279). `Linking` is built at `crates/spindle-cli/src/main.rs:289-300` (`run`) and `:412-418` (`play`). Committed-events adds `state` to `Linking` and passes it from the dispatch at `main.rs:278-306`. Each story adds its field on the line next to `link_within,` in the same struct and literals, so a textual conflict is certain.
  - Headroom's new case `run_component::a_component_reads_its_settle_bound_from_the_setting` (test-step-headroom.md:225) lands in `run_component.rs`. Committed-events edits that file at `:1013-1122` and adds `ticks_restart_as_a_new_activation` there.
  - Neither `main.rs` nor `run_component.rs` is in headroom's Scope, and its entry for committed-events (test-step-headroom.md:321-323) names only `host/component.rs`. Say them with the merge order already chosen. (test-step-headroom.md:278-279, :321-323; committed-events-survive-restart.md:360-361)
- story:committed-events-survive-restart — its entry for headroom still describes a collision that no longer exists and omits the one that does. (committed-events-survive-restart.md:359-368)
  - It says headroom's "new body-read option may join" the `RunComponent` conflicts list at `cli.rs:1326`. Headroom adds no flag and forbids any change to that file (test-step-headroom.md:261-263).
  - It says both stories edit the `REFUSED_WITH_COMPONENT` array and its length, and that the length follows "headroom's and this story's removals" (:352-354, :355-357). Headroom edits neither.
  - It names `Linking :34-43` as this story's alone. Headroom adds `settle_within` there (above).
  - Change the entry to the real surfaces: `Linking`, `main.rs:289-300` and `:412-418`, and `run_component.rs` (a new case from headroom).
  - Drop the "as the parallel-safety critic reads it" reference to a reviewer.

What I read: the two revised bodies in full, plus a diff of each against its `.r1.md` copy. The kpi-take body is unchanged from round 1. I re-read `Linking` and its two literals in `main.rs`, `component.rs:515-535`, and `host/component.rs:55-65`, `:811-825`, `:870-925` (tree at 33363af34). The graph and `depends_on` facts from round 1 are unchanged.

Surfaces: 3 of 3 stories have a cited primary surface, and none are unplaceable. Acceptance reads traced to a producer: 5 in round 1 plus the integration-commit measurement. All are recorded by `depends_on` or are landed stories, except the measurement. That one now states its own ordering in D4, so I do not count it as a gap.

Could not establish:
- Where the host receives its settle bound from. Headroom still calls it inferred (test-step-headroom.md:277), so the `host/component.rs` overlap rests on that inferred reading.
- Out of my lane: the 90 s ceiling is now judged on a commit that includes other units' tests, so headroom's acceptance can fail because of another story's cases. That belongs to the acceptance critic.
- Out of my lane: `story:front-ingress` (not in the set) still says "no shared file" with headroom (front-ingress.md:322-325), while headroom lists `listener.rs` and `surface.rs` as shared.

```findings
- file: <local path>
  line: 278
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "headroom adds settle_within to Linking (crates/spindle-cli/src/component.rs:34-43), which needs an edit at both Linking literals in crates/spindle-cli/src/main.rs (:289-300, :412-418) beside link_within, and adds a case to run_component.rs; story:committed-events-survive-restart adds state to the same Linking and the same main.rs dispatch and edits run_component.rs :1013-1122, so the literals conflict textually; the Scope lists neither main.rs nor run_component.rs and its committed-events entry (:321-323) names only host/component.rs"
- file: <local path>
  line: 359
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the entry for story:test-step-headroom still names a cli.rs conflicts-list collision (a headroom body-read option) and a shared REFUSED_WITH_COMPONENT array length, which headroom no longer touches (test-step-headroom.md:261-263), and it says Linking :34-43 is this story's alone while headroom adds settle_within there and to the main.rs Linking literals; replace the stale surfaces with Linking, main.rs:289-300 and :412-418, and run_component.rs, and drop the reference to the critic"
```
