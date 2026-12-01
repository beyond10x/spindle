---
format: aep.planning-md/3
id: review-result:wave57-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
needs-revision The revision fixes all four round 1 findings, but one new case can't fail, and that leaves the listener's "routes no command" claim unchecked.

story:component-process-observe — `the_observe_listener_routes_no_operation` sends `GET /api/model` and `POST /notes` and expects `404`. `/notes` is not a route of `notes`: a command without a binding is served at `POST /<domain>/commands/<command>`. That route is derived for every command a component accepts, `reached_by: in_process` included. So the case passes even if the observe listener's surface carries `shelf`'s `ShelveNote` route, or every component's routes. Probing `shelf`'s and `pad`'s derived command routes (from the `route` helper) would make it able to fail — .engineering/planning/story/component-process-observe.md:348 (website/docs/concepts/capabilities.md:168-172; crates/spindle-ingress/src/surface.rs:1762-1768; crates/spindle-cli/tests/spindle-cli/run_component.rs:243-265)

The round 1 findings, each fixed:
- **Unguarded listener:** fixed by `the_observe_listener_needs_the_token`, which checks the `401` and `403` (`:340-345`), and `observe_listen_needs_the_token_setting`, which checks the exit 1 naming the variable (`:324-327`).
- **Off-loopback refusal order:** fixed. The token is now set, and D2 runs the checks in a fixed order (`:320-323`, `:177-179`).
- **Observe flags only accepted:** fixed by `the_observe_flags_take_effect_on_a_component`, which checks `mode="aggregated"` and `"capacity": 5`. Both exist: the mode in the `--observe-series` doc, the capacity at `observe.rs:908`.
- **Proxy secret:** fixed by `a_trusting_component_needs_the_proxy_secret_for_a_scrape`. Its expected `403` body matches `Answer::not_proven` (`answer.rs:63-69`).

**What I read:** 1 artifact, the revised body diffed against `component-process-observe.md.r0` (`diff`). In the tree at 6d220ff56 I checked what the new cases depend on:
- the `adversary-served-cascade` fixture: `audit` is reached in process only, and `Audit/rejected` is external.
- `laptop-processes.toml` binds `external.*` to `operator-prompt`, so `source="default"` holds.
- `ExternalAnswer::outcome` is `observe.rs:308-317`.
- `Host::component` and `component_supplied` both go through `open_component`, and `admission_durations.rs:65` exists.
- the guard runs before routing (`listener.rs:1144-1151`, `:1241-1255`).
- the route-derivation rule in `capabilities.md`.

**What I could not establish:**
- I did not run anything.
- The exact derived path of `WriteNote` and `ShelveNote`: I read the docs' rule, not the ESS generator.
- No CLI case scrapes `spindle_admission_duration_seconds` from a component process. The host case plus the existing metrics writer cover that chain in pieces, so I raise no finding.

```findings
[{"file": ".engineering/planning/story/component-process-observe.md", "line": 348, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the_observe_listener_routes_no_operation probes GET /api/model and POST /notes, and /notes is no route of notes (commands are derived at POST /<domain>/commands/<command>, also for an in-process component), so the case passes on a listener whose surface carries shelf's or every component's routes and does not check that it routes no command"}]
```
