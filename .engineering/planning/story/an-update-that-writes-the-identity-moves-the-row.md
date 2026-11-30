---
format: aep.planning-md/3
id: story:an-update-that-writes-the-identity-moves-the-row
kind: story
status: draft
title: An update that writes the subject's identity moves the row
relations:
- serves: vision:spindle
- informed_by: story:value-source-through-a-stored-reference
revision: 1
---
# An update that writes the subject's identity moves the row

## Outcome

An `updates:` outcome whose `sets:` writes the subject's identity field (a re-key, ess/23 `ResolvedOutcome::identity_write`) leaves the row under the new identity and nothing under the old one, as ESS's interpreter does; or, until the kernel runs a re-key, the command is refused as unsupported instead of being taken.

Today the kernel takes the outcome and writes `sets:` into the row's fields while keeping the old identity (`crates/spindle-kernel/src/execute.rs:1971-1986`). The answer says the command was taken; the row stays under the old identity, the new identity names nothing, and later commands that address the new identity answer as if the row did not exist. `crates/spindle-kernel/src/supported.rs` does not refuse such an update. Both `run` and the conformance runner reach it with any model ESS's compiler accepts.

Found by the adversary of wave 49 (story:value-source-through-a-stored-reference); pre-existing at 6f5c8f7c6. Its cases are on the branch `adv/w49-u3` at 1a38cf2f7: `adversary_re_key::a_re_keying_update_rests_under_the_new_identity` and `adversary_related_subject::a_re_keyed_profile_reads_through_its_new_identity`.

## Acceptance

- The two cases above, compared with ESS's interpreter, pass on the memory and the SQLite store.
- A re-key whose new identity is taken answers the model's taken refusal and writes nothing.
- The old identity names nothing after the re-key; a later command addressing the new identity is taken.
