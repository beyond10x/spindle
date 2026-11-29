# Wave 37

**Delivered.** Planned by the coordinator on 2026-11-29 under the host operator's standing rule
(wave scope from accepted epics, budget fixes first). All stories serve vision:spindle.

Integration branch `wave/37`, forked from `main` at af30c3db (wave 36, PR 116). Every line number
in the story is read there. No release follows this wave alone:
it changes only a test; the next wave that changes the product carries it.

## Selection

- `story:tls-plain-request-test-steady` (U1): a test-budget fix. On 2026-11-29 the local gate of
  wave 36 failed once on `spindle-ingress adversary_w31_u3::a_plain_request_on_the_tls_port_is_closed_at_once`
  (`BrokenPipe` in its `send` helper, 0.015 s); the same failure was seen during wave 35.

No epic is active with an accepted story left undelivered. The backlog drafts
`story:control-binds-instance-listeners` (a change of how the control process and its instances fit
together) and `story:refused-bound-marks-an-unknown-commit` (a finding of wave 35) wait for the
operator's acceptance and are not in this wave.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:tls-plain-request-test-steady` | `crates/spindle-ingress/tests/spindle-ingress/adversary_w31_u3.rs` |

One unit; nothing to collide with.
