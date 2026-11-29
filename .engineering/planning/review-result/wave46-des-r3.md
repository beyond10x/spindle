---
format: aep.planning-md/3
id: review-result:wave46-des-r3
kind: review-result
status: active
title: Plan critic (design), round 3, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (1 blocker, 4 warnings). Round 2: 4 fixed.

1. Blocker. periodic D1: rally.table.MatchId is a newtype of String (table.yaml:12-14), so a String-only rule parses m1 as JSON and every rally case fails. Fixed after round 3 as proposed: newtypes and aliases resolve to the base; a case on MatchId.
2. Warning. periodic D3: one Err drops every binding's context; the context case needs a host. Fixed: contexts(ir, lookup) per binding, on rally's IR.
3. Warning. Scope cites advance :2393; it is :2390. Fixed.
4. Warning. wait is for wall-clock loops only; how the served loop gets now. Fixed: Instant::now(), play keeps Scaled.
5. Warning. console: the view error values are [refused] only. Fixed, and the check pins it.
