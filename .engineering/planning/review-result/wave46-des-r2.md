---
format: aep.planning-md/3
id: review-result:wave46-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (1 blocker, 3 warnings). Round 1: 6 fixed, 3 fixed with new problems.

1. Blocker. console D3/D4: the event page measures nothing; binding-level families carry kind=binding, name=<binding>, not the event (families.json:84-89, metrics.rs:1989).
2. Warning. console: error rule values have no machine-readable source except StatusClass.
3. Warning. periodic D3: Host has no clock accessor (host.rs:942 private); take the clock as a parameter.
4. Warning. periodic D1: the placement loader is crates/spindle-control/src/placement.rs:75, not spindle-target; the case cannot live in spindle-target/tests; Host::ir is :1519, :1390-1396 collects field names.
