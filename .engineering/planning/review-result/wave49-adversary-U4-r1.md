---
format: aep.planning-md/3
id: review-result:wave49-adversary-U4-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 49 U4
relations:
- reviews: story:view-filter-on-optional-field
revision: 1
---
U4 adversary round 1 (view-filter-on-optional-field), cases at 75e573c93 on adv/w49-u4: NEEDS-CHANGE, 4 red, introduced.
F1 warning, view.rs:853: the hint named only the Optional fields the first refused row lacked, so following it could leave the read refused.
F2 warning, view.rs:1061: the guarded form was printed with a lossy writer: a numeric-looking or comma-holding text literal and a field operand did not compile when pasted back.
N1 note, view.rs:1053: the several-fields branch had no unit case.
Green: >= on an Optional Integer and != against a parameter answer the rows the author meant.
