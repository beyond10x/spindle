---
format: aep.planning-md/3
id: review-result:wave46-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (1 blocker, 3 warnings). Round 1: 6 fixed.

1. Blocker. console: error rule values must be values MetricLabel defines, but MetricLabel enumerates label names only; only status_class has a value enum (StatusClass, observe.yaml:665-672).
2. Warning. console: 'the one counter whose labels include the rule's labels' is not one family; the family must also carry the rule's label.
3. Warning. periodic: a_non_string_field_is_parsed needs a binding with an integer context field; rally has only match_id.
4. Warning. periodic: run_component_ticks_rally accepts refused pre-OpenMatch tick lines; the help case must say which sentences go (run --component) and which stay (--stdin :354, --clock :698).
