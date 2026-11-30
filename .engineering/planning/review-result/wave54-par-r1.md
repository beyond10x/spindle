---
format: aep.planning-md/3
id: review-result:wave54-par-r1
kind: review-result
status: active
title: Plan critic (parallel safety), round 1, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:committed-events-survive-restart
revision: 1
---
needs-revision

Two stories need changes: `story:test-step-headroom` (two findings) and `story:committed-events-survive-restart` (one). `story:kpi-take-refuses-an-empty-measurement` collides with neither of them or with the neighbour `story:front-ingress`, beyond the shared `CHANGELOG.md` `[Unreleased]` and `AGENTS.md` (separate hunks), which its Scope already admits (kpi-take-refuses-an-empty-measurement.md:226-234).

Findings:

- story:test-step-headroom — its new `run` options (body read, and the settle and write bounds for a child `run --component`) land in `crates/spindle-cli/src/cli.rs` and `crates/spindle-cli/src/component.rs`, and `REFUSED_WITH_COMPONENT` in `run_component.rs` is a surface it never lists. `story:committed-events-survive-restart` edits all of these. Cited: `cli.rs:754` holds `request_timeout` and `:1326` holds it in the `RunComponent` `conflicts_with_all` list, which committed-events edits. `run_component.rs:1018` declares `[&[&str]; 27]`, which committed-events changes to 26. A served-only flag from headroom would change it to 28, a certain textual conflict. "Host's link settings" is inferred to be `Linking` (`crates/spindle-cli/src/component.rs:34-43`), which committed-events also edits. The Scope lists only `main.rs:347-388` and `cli.md:163` for the new option, and the neighbour entry for committed-events names only `component.rs` and `cli.rs` help. Say the shared surfaces, or split them. (test-step-headroom.md:132-135, :228-229, :257-262; committed-events-survive-restart.md:261-265, :315)
- story:committed-events-survive-restart — its entry for `story:test-step-headroom` names only slow tests in `run_component.rs` and the `step_ms` baseline. It omits the cited overlap in `crates/spindle-host/src/host/component.rs`, where headroom edits `:59-63` and `:909-922`. That is the wait inside `settle_links`, `:823` on, which the replay waits through and which sits next to the `settle_remote` hunk at `:811-820`. It also omits the shared `cli.rs` conflicts list, the `REFUSED_WITH_COMPONENT` array and the regenerated `cli.md`. The two hunks in `component.rs` are about 90 lines apart, so this is a collision on one function pair that neither body admits. The body has to name it, with an ordering edge or a split. (committed-events-survive-restart.md:320-322; test-step-headroom.md:223-225, :260-262)
- story:test-step-headroom — its acceptance reads the step time and the median of `test.workspace.step_ms` (at most 90 s on 20 attempts, median under 76299), and D4 seeds the baseline from those attempts. The story says it runs beside committed-events, which adds multi-process split cases to that step; front-ingress, a neighbour that may join later, adds 19 process cases. committed-events' own Scope says the figure "moves with both" (committed-events-survive-restart.md:321-322). No `depends_on` edge runs between them, and the body does not say which commit the 20 attempts measure. As drafted, the 90 s figure and the seeded median can be proven on a branch without the tests the integration branch then adds. Name the missing edge from headroom to committed-events, or restate that the measurement and seed run on the merged integration commit. (test-step-headroom.md:159-165, :168-172, :201-208; committed-events-survive-restart.md:321-322)

What I read: 4 story bodies line by line (the 3 in the set plus front-ingress as a neighbour). I also read the critic procedure and rubric. Commands: `aep plan artifact graph` and `aep plan artifact show` for the three stories and five related stories. I checked the tree at 33363af34 with `sed` and `grep` on `cli.rs`, `main.rs`, `host/component.rs`, `host.rs`, `crates/spindle-cli/src/component.rs`, `run_component.rs`, `store.rs`, and `AGENTS.md` rows 36-44.

Surfaces: 3 of 3 stories have a cited primary surface, with inferred sub-surfaces listed in each Scope. None are unplaceable. Acceptance reads traced to a producer in the set or already landed: 5. `depends_on` records 3 (committed-events on `story:run-one-component`, `story:events-read-from-store` and `story:command-with-unpublished-event-served`, all implemented). One is a relation of `informed_by` to an implemented story (kpi-take on `story:kpi-release-artefact-figures`). One has no edge: headroom's step figure reads tests from committed-events (finding 3).

Could not establish:
- Where headroom's "host's link settings" live: the body calls it inferred (test-step-headroom.md:224), so finding 1's `component.rs` overlap rests on an inferred surface.
- Out of my lane: `story:front-ingress` states "no shared file" with headroom (front-ingress.md:322-325), but headroom cites `listener.rs`, `surface.rs`, `cli.rs` and `serve.rs` as shared (test-step-headroom.md:257-259). Reconcile if front-ingress joins.
- Out of my lane: headroom says kpi-take "has no Scope" (test-step-headroom.md:264-265), which is stale because it now has one.

```findings
- file: <local path>
  line: 132
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the new run options for the body read and the settle/write bounds land in crates/spindle-cli/src/cli.rs (beside request_timeout :754, and in the RunComponent conflicts list :1326), in crates/spindle-cli/src/component.rs (Linking, inferred as the link settings) and in REFUSED_WITH_COMPONENT (run_component.rs:1018, [..; 27]), all edited by story:committed-events-survive-restart (27 to 26 versus 27 to 28); the Scope lists none of these files and names no ordering or split"
- file: <local path>
  line: 320
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the entry for story:test-step-headroom omits that both edit crates/spindle-host/src/host/component.rs (headroom :59-63 and :909-922 in settle_links, this story :811-820 settle_remote and the replay's wait), the cli.rs conflicts list, REFUSED_WITH_COMPONENT and the regenerated cli.md; the shared surfaces are cited and the body names neither an ordering edge nor a split"
- file: <local path>
  line: 201
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance and the D4 seed read the Gate step time (at most 90 s, median under 76299) of one commit of this change, while story:committed-events-survive-restart adds multi-process cases to that step (its Scope :321-322 says step_ms moves with both) and no depends_on edge runs between them; the body does not say the 20 attempts run on the merged integration commit, so the figure can be proven on a branch without the tests the merge adds"
```
