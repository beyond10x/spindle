---
format: aep.planning-md/3
id: review-result:wave54-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 54
relations:
- reviews: story:test-step-headroom
- reviews: story:committed-events-survive-restart
revision: 1
---
needs-revision

- story:test-step-headroom — the Outcome sets a 90 s ceiling (30 s of headroom) and changes product code in five crates, but no sentence of `epic:kpi-ratchet` promises either. The body cites no parent sentence for it, so the Outcome or Why needs to say which sentence it serves. The epic's only budget-defect decision, D3, names the macOS lanes and the generated-page check, and the epic's Why reports the step as inside its 120 s bound. — <local path> (nearest parent text: `epic:kpi-ratchet` Outcome "Test figures: … the test step's time, the slowest test", and D3)

The other two stories trace to their parents.

**story:committed-events-survive-restart**
- It claims the epic's third outcome bullet (events committed before a crash are delivered, timer ticks stated as a limit) and the SIGKILL acceptance line.
- It claims the held-directory refusal for component processes, which `story:state-directory-lock` leaves out ("Component processes are not in this story").
- Its narrowings are all named: D2 (`at_most_once` events are not replayed), D5 (no relink), D6 (served runs are not covered).
- `/api/events` read from the store is `story:events-read-from-store`, which is implemented.
- `Store` trait changes, the PostgreSQL path for `run --component`, and the docs and status items all trace to the epic's outcome. The epic's exclusions are respected: no durable timers, no several-instance or lease work (`database_lease` is refused with `--component`).

**story:kpi-take-refuses-an-empty-measurement**
- It serves the epic's "a figure missing" failure and `task check:kpi`, and `story:kpi-ratchet-check` and `story:kpi-test-figures` do not claim this refusal.
- The `take` closing line (D3) is the one part with no parent sentence. It is the other half of the bug the story's Why describes, so I do not count it as a finding.

**What you read**
- Three story bodies, the two epics (`aep plan artifact show` for each, run in the wave-53 tree), and `aep plan artifact graph`.
- The related stories `story:run-one-component`, `story:postgres-store`, `story:state-directory-lock`, `story:events-read-from-store`, `story:test-step-within-budget`, `story:kpi-test-figures`, `story:kpi-ratchet-check` and `story:kpi-sampled-band-holds-runner-spread`.
- A grep of the three bodies for names, companies and local paths found none.

**Promises extracted from the parents**
- `epic:split-run`: 11 promises (5 outcome bullets plus 6 acceptance lines), of which 3 are claimed by this set. The other 8 belong to stories outside it, per the epic's own delivery table.
- `epic:kpi-ratchet`: 10 outcome bullets and 4 decisions. 2 stories of this set trace to them, and the rest are claimed by the lane stories already in the store.

**What I could not establish**
- No story asserts that a `run --component` process bound to PostgreSQL answers its rows after a restart (split-run acceptance line 2). `story:postgres-store` tests it with `run`, and the PostgreSQL case in `story:committed-events-survive-restart` checks event delivery, not rows. I could not tell whether "restarted component" in the epic means the split process, so I report no finding.
- Out of my lane:
  - `story:committed-events-survive-restart`, `story:test-step-headroom` and `story:kpi-take-refuses-an-empty-measurement` share `CHANGELOG.md` and `AGENTS.md`.
  - The headroom story and the restart story both move `test.workspace.step_ms`.
  - The headroom story adds a public `run` option only to shorten a test wait.

```findings
- file: <local path>
  line: 5
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the Outcome sets a 90 s ceiling (30 s of headroom) and changes product code in five crates, but no sentence of epic:kpi-ratchet promises either (its D3 names only the macOS lanes and the generated-page check, and its Why reports the step inside its 120 s bound), and the body cites no parent sentence it serves"
```
