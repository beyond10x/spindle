---
format: aep.planning-md/3
id: review-result:wave46-acc-r3
kind: review-result
status: active
title: Plan critic (acceptance), round 3, on wave 46
relations:
- reviews: story:periodic-bindings-in-run
- reviews: story:console-pages-specified
revision: 1
---
Verdict: needs-revision (1 blocker, 4 warnings). Round 2: 4 fixed.

1. Blocker. periodic D1: rally's match_id is rally.table.MatchId, a newtype of String; parsing it as JSON fails every rally case. Fixed after round 3: a type resolves through newtypes and aliases to its base; a case on MatchId.
2. Warning. periodic D6: a refused tick goes to stderr, not a JSON line (component.rs:574-602, host.rs:273-278). Fixed: D6 says so.
3. Warning. console: sections for levels without a histogram (admission, queue, deployment) unclear. Fixed: no section.
4. Warning. console: the view error values are not pinned. Fixed: [refused]; request [4xx, 5xx].
5. Warning. console: the request page has nothing to select by. Fixed: it reads every series of its level.
