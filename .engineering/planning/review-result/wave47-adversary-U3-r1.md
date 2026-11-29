---
format: aep.planning-md/3
id: review-result:wave47-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 47 U3
relations:
- reviews: story:kpi-catalogue-specified
revision: 1
---
U3 adversary round 1: findings cover 20c9503cb; cases 5ddb97d76 on adv/w47-catalogue (scripts/kpi-catalogue.adversary-test.sh, task check:kpi-catalogue-adversary in check). Verdict NEEDS-CHANGE; executed 7 -> 20, red 6.

Findings:
F1 blocker NEEDS-CHANGE introduced, Taskfile.yml:403-404: the refusal task's `BUNDLES: sh: mktemp -d` is the fixture task's cached value in one task process; the fixture task's defer removes it, so `task check` (and the Gate) fails at check:the_kpi_fixtures_refuse_what_they_must.
F2 warning CONFIRMED introduced, Taskfile.yml:394: no step compares a catalogue with its lane enum: an unknown id, a missing variant, an entry in another lane's file and a duplicate entry pass.
F3 note INFEASIBLE introduced, Taskfile.yml:391-392: a fixture in ess/fixtures/kpi/ other than baseline-*.json / measurement*.json is never validated.
F4 note CONFIRMED introduced, crates/spindle-kpi-api/types.rs:60: Integer fields are serde_json::Number, so parsing a baseline accepts 1.5 and -1; spindle-kpi must validate against the schema itself (story:kpi-ratchet-check).

Red cases: id-no-enum-holds, variant-without-entry, entry-in-another-lane, duplicate-entry, fixture-no-pattern-names, one-task-process.
Green attacks: negative tolerance refused; unknown lane/job/better refused at pointer; refusal task exact; new file names picked up; drift check refuses a hand edit; the 35-figure table matches.
