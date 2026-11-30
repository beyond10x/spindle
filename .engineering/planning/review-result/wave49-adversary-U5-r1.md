---
format: aep.planning-md/3
id: review-result:wave49-adversary-U5-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 49 U5
relations:
- reviews: story:command-input-decimal-text
revision: 1
---
U5 adversary round 1 (command-input-decimal-text), cases at c71544f81 on adv/w49-u5: NEEDS-CHANGE, 3 red, introduced.
B1 blocker, wire.rs:123: one Decimal value answered two texts (100 for an integral spelling, 100.0 for 1e2). Case one_decimal_value_answers_one_text_whatever_its_spelling.
W1 warning, surface.rs:104 with typed.rs:61: the same text 100 read differently from the path and the body.
W2 warning, answer.rs:867: a header sourced from a Decimal input echoed the spelling sent.
Green: the grammar refuses and admits as ESS publishes it; nested Decimal strings and identities are held as the numbers they spell; boundary binary64 values answer texts that read back.
