---
format: aep.planning-md/3
id: review-result:wave57-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 57
relations:
- reviews: story:component-process-observe
revision: 1
---
needs-revision

story:component-process-observe — no case shows that the `--observe-listen` listener is guarded. Nothing checks for a `401` without the token, a `403` on a wrong `Host`, or an exit 1 naming `SPINDLE_SETTING_INGRESS_TOKEN` when the token is missing, so a listener bound without a guard passes every case. The Outcome's "guarded the same way (D2, D3)" and D3's "Without it the run exits 1 naming the variable" have no check — .engineering/planning/story/component-process-observe.md:258

story:component-process-observe — the setup of `observe_listen_off_loopback_is_refused` does not say whether `SPINDLE_SETTING_INGRESS_TOKEN` is set. D3 makes a missing token exit 1 naming that variable, so a correct build can exit 1 naming the variable, not the address, and fail the case. The setup has to set the token or fix which check runs first — .engineering/planning/story/component-process-observe.md:274

story:component-process-observe — `the_observe_flags_are_taken_with_component` only shows that clap accepts the flags (exit 1, not 2). No case shows `--observe-requests` or `--observe-series` taking effect on a component (for example `spindle_metrics_series_mode{mode="aggregated"}` in a component's scrape), so the Outcome's "with the meaning they have on a served run" (`:18-19`) has no check — .engineering/planning/story/component-process-observe.md:284

story:component-process-observe — the Outcome says that where the ingress trusts a front's caller, a scrape also needs the proxy's secret. No new case and no listed guard scrapes a component started with `--trusted-caller-header`/`--trusted-caller-secret` without `Spindle-Proxy-Secret`, and `git grep __spindle` finds no such case in `front.rs`, `run_component.rs` or `split_view.rs` — .engineering/planning/story/component-process-observe.md:11

What I read: 1 artifact, `story:component-process-observe` (the scratch body in full, plus the store draft, revision 3, through `aep plan artifact show`), and `epic:runtime-observability-depth`. In the tree at 6d220ff56 I checked every location an acceptance case depends on:
- `cli.rs` (RunComponent conflicts, observe flag defaults, `:366-368`)
- the `notes` and rally fixtures, which show whether each component is reached over the network or in process
- `metrics.rs`: a series is written only once counted, and the default mode is `per-command`
- the label set of `spindle_external_causes_total` and its `outcome="approved"` precedent in `http_cause.rs`
- the order of the guard checks in `listener.rs`
- console routes are off by default (`surface.rs:1791`), which bears on the `/api/model` `404`
- `START_WITHIN` per file; `CASES`; `a_missing_peer_is_named`; the refused rows at `:1039-1041`; the rally cases in `topology.rs` that act as guards

What I could not establish:
- I did not run the tests, so these are not checked by running: the exact summed counts in `the_split_counts_add_up` (the story also calls this inferred), that a surface with no component routes nothing, and that `Host::component` opens on memory stores with nothing linked.
- Out of my lane (design or scope): `the_split_counts_add_up` waits up to 30 s each on four process starts, ten commands and four scrapes. Against the 60 s per-test bound that needs a deadline shared across the case, plus a `KILL` budget assertion like the ones already in `run_component.rs:46-84`.

```findings
[{"file": ".engineering/planning/story/component-process-observe.md", "line": 258, "category": "acceptance", "severity": "blocker", "verdict": "needs-revision", "origin": "introduced", "message": "no case shows the --observe-listen listener is guarded (401 without the token, 403 on a wrong Host, or exit 1 naming SPINDLE_SETTING_INGRESS_TOKEN when it is missing), so a listener bound without a guard passes every case and D3 has no check"}, {"file": ".engineering/planning/story/component-process-observe.md", "line": 274, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "observe_listen_off_loopback_is_refused does not say whether SPINDLE_SETTING_INGRESS_TOKEN is set, and D3 makes a missing token exit 1 naming that variable, so a correct build can fail the case's 'naming the address'"}, {"file": ".engineering/planning/story/component-process-observe.md", "line": 284, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the_observe_flags_are_taken_with_component only shows clap accepts the flags; no case shows --observe-requests or --observe-series take effect on a component, so the Outcome's 'with the meaning they have on a served run' has no check"}, {"file": ".engineering/planning/story/component-process-observe.md", "line": 11, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the Outcome's proxy-secret requirement on an ingress that trusts a front has no case and no listed guard: nothing scrapes a component started with --trusted-caller-header/--trusted-caller-secret without Spindle-Proxy-Secret"}]
```
