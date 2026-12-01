---
format: aep.planning-md/3
id: approval-record:wave55-approval
kind: approval-record
status: accepted
title: 'Wave 55: one front ingress serves a split run''s whole surface'
relations:
- decides: story:front-ingress
revision: 2
transitions:
- {from: "draft", to: "accepted", at: "2026-12-01T10:22:31Z", actor: "human:operator", revision: 2}
---
Wave 55 takes `story:front-ingress` (U1). The owner accepted the story on 2026-11-30 with D2 A: the front proves the caller and passes it to the component in `Spindle-Caller`, with the secret of `--front-secret <FILE>` in `Spindle-Proxy-Secret`; a component started with `--trusted-caller-header` and `--trusted-caller-secret` trusts it, and a mismatch fails closed. The caller source is added to `architecture-decision-record:http-caller-proof`. The coordinator approved the wave on 2026-12-01 under the owner's standing order that spindle keeps moving with its planned features.

Plan review: the body was refreshed against 27f749ad8 (wave 54 integrated) and judged by four critics. Round 1: acceptance, design and parallel safety asked for revisions; scope approved. Round 2: acceptance, design and parallel safety approved.

Decisions taken with the plan: the front finds each component through `SPINDLE_INGRESS_OF_<COMPONENT>` and the setting `ingress_token` (D1 A); the forwarder lives in `crates/spindle-cli/src/front.rs`, and `crates/spindle-ingress` gains no HTTP client; a flag that needs a host in the front process is refused with `--front` (exit 2). The story depends on `story:committed-events-survive-restart` and `story:test-step-headroom`, both delivered in wave 54.
