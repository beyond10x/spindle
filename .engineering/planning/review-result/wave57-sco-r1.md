---
format: aep.planning-md/3
id: review-result:wave57-sco-r1
kind: review-result
status: active
title: Plan critic (scope), round 1, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
needs-revision

story:component-process-observe — the epic promises "With rally split into three `run --component` processes, each process answers the four routes for its own component", but on rally the acceptance only scrapes `/__spindle/metrics` (`the_split_counts_add_up`); the other three routes are checked on `grants` and `notes`. The store draft checked topology on rally and the body does not say this was dropped, so `the_split_counts_add_up` (or a sibling case on the same four processes) should also GET `/families`, `/requests` and `/topology` on each split rally process, and check that each topology holds only its own component — .engineering/planning/epic/runtime-observability-depth.md:60-61; .engineering/planning/story/component-process-observe.md:294-296

story:component-process-observe — the epic says every component process exposes "admission once per component at start". The body drops `spindle_admission_duration_seconds` on a component host ("That stays", "Not in this story") without a reason or a story that takes it later. `story:admission-durations` covers only the served run's reader. The body should either give the reason and the story that takes it, or claim it — .engineering/planning/epic/runtime-observability-depth.md:18-26; .engineering/planning/story/component-process-observe.md:106-107, :452

**What I read:** 1 story body from scratch and the older store draft, the parent epic, and 4 related stories (admission-durations, trace-crosses-processes, kubernetes-scrape-marks, control-process-metrics). Commands: `aep plan artifact show` on each of those, and `aep plan artifact graph` filtered for edges. I took 8 promises from the parent within this story's slice and traced 6 of them to the body:
- the four routes;
- the external-cause level (D6);
- the front exclusion, kept;
- traces across processes, handed to `story:trace-crosses-processes`.

The other 2 are covered only in part: the rally acceptance line is narrowed, and admission on a component is named but has no reason or owner. Nothing reaches past the parent: `--observe-listen` (D2) and the topology filter (D4) both come from "each process ... for its own component". No other story claims the same outcome.

**What I could not establish:**
- Whether the rally players really have no ingress, so that `--observe-listen` is the right place to scrape them. The body asserts it and I did not read it in `examples/rally/ess/components.yaml`.
- Out of my lane (acceptance): `the_split_counts_add_up` starts 4 processes and its time has not been measured (body :462). That is a risk against the 60 s bound per test.

```findings
[{"file": ".engineering/planning/epic/runtime-observability-depth.md", "line": 60, "category": "scope", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the epic promises \"With rally split into three `run --component` processes, each process answers the four routes for its own component\", but on rally the acceptance only scrapes `/__spindle/metrics` (`the_split_counts_add_up`); the other three routes are checked on `grants` and `notes`. The store draft checked topology on rally and the body does not say this was dropped, so `the_split_counts_add_up` (or a sibling case on the same four processes) should also GET `/families`, `/requests` and `/topology` on each split rally process, and check that each topology holds only its own component"}, {"file": ".engineering/planning/epic/runtime-observability-depth.md", "line": 26, "category": "scope", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the epic says every component process exposes \"admission once per component at start\". The body drops `spindle_admission_duration_seconds` on a component host (\"That stays\", \"Not in this story\" at story :106-107, :452) without a reason or a story that takes it later. `story:admission-durations` covers only the served run's reader. The body should either give the reason and the story that takes it, or claim it"}]
```
