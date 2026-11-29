---
format: aep.planning-md/3
id: review-result:wave43-u3-des-r1
kind: review-result
status: active
title: Plan critic (design), round 1, on wave 43 U3
relations:
- reviews: story:concurrent-reads-deadline-case-steady
revision: 1
---
Verdict: needs-revision (2 blockers).

1. Blocker. D1 said neither where `joins` takes a block's start nor that the switch wait obeys the deadline: the wait at `:317` exits once `taken >= switch` even after a sleep that ran past the deadline, and `:320` checks `taken` but not the clock, so a start taken when the first command begins could fall after the deadline with no defect behind it. D1 should name the start as the instant the first command begins and add a clock test to the break at `:320`.
2. Blocker. The named mutant (the check at `:311` removed) almost never starts a late block. A mutant that moves the deadline one block later at `:311`, `:317` and `:320` starts one, passes today's 3.7 s bound and is caught only by recorded starts.

Checked: the case still catches what it was written for (the block count stays); the other callers of `joins` are not weakened if they ignore the starts; no product crate changes. Note: the case was added in `164fff197`, not `6630b3b76`.
