---
format: aep.planning-md/3
id: review-result:wave49-par-r3
kind: review-result
status: active
title: Plan critic (parallel safety), round 3, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision (parallel-safety critic, round 3, wave 49)
Round-2 findings 1-5 resolved.
1. blocker, decimal (D9 :180-181, scope :12-60): AGENTS.md:40 holds 'one spindle-egress/1 body per event' and cloudspec edits the same line (:200, :311). Also docs/design/spindle.md:433 names spindle-egress/1.
2. warning, probes (:253-255) and cloudspec (:337-342): neither names decimal's cli.rs:255 and status.rs:502 hunks.
3. warning, decimal (:338-340): shares crates/spindle-ingress/tests/spindle-ingress/main.rs with cloudspec; state alphabetical insertion points (decimal_wire between concurrent_reads and ess_http_shapes; secret_header between router and served; kernel decimal_text after decimal_identity :92, related_subject_values among related_* :123-126).
4. warning, decimal (:321): 'last of the three' -> state one total order of the five.
5. warning, cloudspec (:267-269): 'no file under crates/spindle-ingress/tests but main.rs and the new module is edited' fails on the merged tree; scope it to this story's own diff.
