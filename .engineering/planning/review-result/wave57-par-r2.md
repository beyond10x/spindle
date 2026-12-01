---
format: aep.planning-md/3
id: review-result:wave57-par-r2
kind: review-result
status: active
title: Plan critic (parallel safety), round 2, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
needs-revision

Both round 1 findings are fixed:
- **Finding 1 (the `--observe-listen` address):** fixed. Every case where a child binds `--observe-listen` itself now runs in `run_component.rs` and takes `CASES` places 7 to 12, on the case's own loopback host with a held port (body `:267-272`). The Details section agrees: "gains six names" (`:520`).
- **Finding 2 (stored scope):** fixed. You record the scope at approval from "Files the change lands on" (`:449-480`), and that list now has `main.rs`, `topology.rs`, the three `spindle-host` files and the documents, and drops `observe.rs`.

One new finding:

story:component-process-observe — the body says "Every other new case hands its listeners over or exits before it binds anything" (`:271-272`), but `a_component_counts_its_external_answers` does neither. It is started by `split` (`:390`), and `split` gives the child an ingress port that `free_ingress` picked on `127.0.0.1` and let go (`crates/spindle-cli/tests/spindle-cli/split_causes.rs:334-339`, `:343-353`). The child then binds that port itself, so a test running beside it can take the port first. The body should either name this case as an exception that keeps the delivered file's pattern, or hand its ingress over — .engineering/planning/story/component-process-observe.md:271

**What I read:** 1 artifact: the diff between round 1 and round 2, and the new sections in full. In tree 6d220ff56: `component.rs:417-474`, `split_causes.rs:330-360`, the fixture paths `served-http-cause` and `adversary-served-cascade`, and that `spindle-host/tests/spindle-host/admission_durations.rs` exists.
- Surfaces: 1 item placed from cited files, 0 placed only by inference, 0 not placed.
- Acceptance reads with a producer inside the set: 0.
- Producers outside the set: `story:cross-component-view-refused` (the `split-view` fixture and the `grants` launcher) and `story:front-ingress`. The body names both as `depends_on` edges, and the story starts after pull request 155 merges. The edge from `story:trace-crosses-processes` is named, with that story's later places in `CASES` (`:559-562`).

**What I could not establish:**
- Whether `desk`'s ingress in the place 12 case is handed over. The setup does not say, and `run_component.rs`'s module rule covers it (`:9-12`).
- The measured times of the two rally cases. Out of my lane (acceptance or design).

```findings
[{"file": ".engineering/planning/story/component-process-observe.md", "line": 271, "category": "parallel-safety", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the body says every other new case hands its listeners over or exits before binding (:271-272), but a_component_counts_its_external_answers is started by split (:390), which gives the child an ingress port free_ingress picked on 127.0.0.1 and let go (split_causes.rs:334-339, :343-353), so a test running beside it can take the port first; the body should name this case as an exception that keeps the delivered file's pattern, or hand its ingress over"}]
```
