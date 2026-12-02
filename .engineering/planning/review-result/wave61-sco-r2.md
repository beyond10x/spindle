---
format: aep.planning-md/3
id: review-result:wave61-sco-r2
kind: review-result
status: active
title: Plan critic (scope), round 2, on wave 61
relations:
- reviews: story:otlp-trace-export
revision: 1
---
approve

The round-0 finding is resolved. "Not in this story" now says that no story claims export from `run --component`, and it states why. It quotes `trace-crosses-processes.md:41` as the reason the export is needed. It names the owner and what that story must add in its own refresh: a `depends_on story:otlp-trace-export` edge and a scope line for starting the exporter under `run --component`. The coordinator records this as a note on that draft. The handoff is therefore an honest, named omission rather than a dangling claim. See `<local path>`, with matching edits at the "Would collide with" entry for that story and in D4.

The other round-1 changes are additions that serve this story's own outcome, and none reaches beyond the epic:
- Failing-receiver and timeout cases.
- A committed OTLP/JSON example under `crates/spindle-cli/tests/fixtures/otlp/`.
- D4 keyed on the first span, so the later story reads the attribute the same way.
- The sentence edits for the 33rd family in `ess/domains/observe.yaml` and `docs/design/observe.md`.
- A new exclusion for `--front` and `deploy`'s control process, which the epic's "run and every component process" outcome does not promise anyway.

**What I read:** the full diff of the revised body against `otlp-trace-export.md.r0`. I re-read the epic, `story:trace-crosses-processes` and the graph in round 1, and nothing in the store has changed since. The 8 epic promises are all still traced.

**What I could not establish:** nothing. Whether the new tests can be checked, whether D4's first-span rule holds together, and wave collisions are out of my lane and did not set the verdict.

```findings
[]
```
