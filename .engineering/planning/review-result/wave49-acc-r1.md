---
format: aep.planning-md/3
id: review-result:wave49-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision (acceptance critic, round 1, wave 49)

1. warning, run-reads-cloudspec-environment (:146-148): a_flag_wins_over_its_variable passes before; label guard; add a red-first precedence case (e.g. flag given with a bad variable still runs).
2. blocker, spec-inputs-through-symlinks (:122-124, layout :112-115): the manifest-less layout still holds ess-inputs.yaml in the real directory, which the walk (lib.rs:395-412) would load; state no ess-inputs.yaml anywhere and name the expected file set. (Story leaves wave 49.)
3. warning, command-input-decimal-text (:168-169): no case for a Decimal in a command response or error field; add one each, guard or fails-before.
4. warning, command-input-decimal-text (:180-182): docs case names no literal; D6 wrongly says the page says 'as a decimal string' (specification.md:195 ends 'a Decimal as ESS writes it.'). Name the phrase; correct D6.
5. warning, command-input-decimal-text (:164-166): AllLockers fields anchor (cabinet.yaml:126-141) has no rent at 8e674418b; write that the fixture gains it.
6. warning, value-source-through-a-stored-reference (:140-141): status row status.rs:278 new text has no case; add a case that the row drops 'A chain that starts at a field of the subject stays refused' and holds the D6 sentence.
Out of lane: website/data/status.json 'Values read through two rows' is :212 not :210.
