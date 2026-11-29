---
format: aep.planning-md/3
id: review-result:wave46-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (1 blocker, 5 warnings).

1. Blocker. console-pages-specified: nothing proves each measure rule picks exactly one family in families.json (or none for an absent errors), or that D3's page-kind-to-level map holds.
2. Warning. console-pages-specified: nothing checks sources or that each page carries its model URL; a no-server derivation has no URL.
3. Warning. console-pages-specified: the system/request line names no ids; the served-review external line names no count (3, topology.rs:542-544).
4. Warning. periodic-bindings-in-run: a_stepped_clock_fires_no_tick sends no OpenMatch and waits no real time, so it is true before the work.
5. Warning. periodic-bindings-in-run: D4 (leader only) and D5 (drain, reset) have no acceptance line.
6. Warning. periodic-bindings-in-run: the changed help and prose (cli.rs, rally.md, environment-and-admission.md) have no check; docs-check covers generated pages only; one bullet joins two outcomes.
